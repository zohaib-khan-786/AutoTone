//! Golden-image harness skeleton (P0-8).
//!
//! A case is `(input PNG, expected PNG, tolerance)`. The renderer is a trait so
//! the CPU reference pipeline (P1-2) and the GPU path (P2-1) plug in without
//! changing the harness. Until those exist, the registered renderer is
//! `identity`: it proves the harness, the PNG I/O and the comparison logic on
//! the synthetic charts, and it fails if any of them drifts.
//!
//! `--update` rewrites the expected images. docs/09 §4 requires a
//! `PIPELINE_VERSION` bump in the same change whenever pixels change; the
//! identity renderer cannot change pixels, so an update here is a harness fix.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::pngio;

/// One golden case, as stored in `testdata/golden/cases.json`.
#[derive(Debug, Deserialize)]
pub struct Case {
    /// Stable case name, used in reports.
    pub name: String,
    /// Input PNG, relative to the repository root.
    pub input: String,
    /// Expected PNG, relative to the repository root.
    pub expected: String,
    /// Maximum allowed absolute difference per channel (0..=255).
    pub max_abs_diff: u8,
    /// Renderer name; `identity` when absent (P0-8 cases).
    #[serde(default)]
    pub renderer: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CaseFile {
    schema: u32,
    cases: Vec<Case>,
}

/// A renderer turns input RGB8 into output RGB8. The pipeline stages implement
/// this once they exist; `identity` is the P0-8 placeholder.
pub trait Renderer {
    /// Human-readable name for reports.
    fn name(&self) -> &'static str;
    /// Render one image.
    fn render(&self, width: u32, height: u32, rgb: &[u8]) -> Result<Vec<u8>, String>;
}

/// P0-8 harness renderer: no pixel change.
pub struct Identity;

impl Renderer for Identity {
    fn name(&self) -> &'static str {
        "identity"
    }

    fn render(&self, _width: u32, _height: u32, rgb: &[u8]) -> Result<Vec<u8>, String> {
        Ok(rgb.to_vec())
    }
}

/// CPU-reference renderer: sRGB → linear Rec.2020 → B2/B3/C2/C3 → sRGB.
///
/// The parameters are [`at_pipeline_ref::stages::demo_adjustments`], a
/// non-neutral edit that exercises every implemented stage. A golden diff here
/// means the stage math or its constants changed, which must come with a
/// `PIPELINE_VERSION` bump (CLAUDE.md §6 rule 9).
pub struct CpuRef;

impl Renderer for CpuRef {
    fn name(&self) -> &'static str {
        "cpu_ref"
    }

    fn render(&self, width: u32, height: u32, rgb: &[u8]) -> Result<Vec<u8>, String> {
        let to_rec2020 = at_color::SRGB
            .rgb_to_xyz()
            .and_then(|xyz| at_color::REC2020.xyz_to_rgb().map(|r| (xyz, r)))
            .ok_or_else(|| "colour matrices are degenerate".to_owned())?;
        let (srgb_to_xyz, xyz_to_rec2020) = to_rec2020;
        let to_srgb = at_color::REC2020
            .rgb_to_xyz()
            .zip(at_color::SRGB.xyz_to_rgb())
            .ok_or_else(|| "colour matrices are degenerate".to_owned())?;

        let mut pixels = Vec::with_capacity(rgb.len());
        for chunk in rgb.as_chunks::<3>().0 {
            let encoded = [
                f32::from(chunk[0]) / 255.0,
                f32::from(chunk[1]) / 255.0,
                f32::from(chunk[2]) / 255.0,
            ];
            let linear = [
                at_color::decode_srgb(encoded[0]),
                at_color::decode_srgb(encoded[1]),
                at_color::decode_srgb(encoded[2]),
            ];
            let xyz = srgb_to_xyz.apply(linear);
            pixels.extend_from_slice(&xyz_to_rec2020.apply(xyz));
        }

        let mut image = at_types::DecodedImage {
            pixels,
            width,
            height,
            meta: at_cli_meta(width, height),
        };
        at_pipeline_ref::render(&mut image, &at_pipeline_ref::stages::demo_adjustments());

        let mut out = Vec::with_capacity(rgb.len());
        for chunk in image.pixels.as_chunks::<3>().0 {
            let xyz = to_srgb.0.apply([chunk[0], chunk[1], chunk[2]]);
            let encoded = to_srgb.1.apply(xyz);
            for v in encoded {
                let v = at_color::encode_srgb(v);
                out.push((v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
            }
        }
        Ok(out)
    }
}

/// Minimal metadata for the synthetic charts; nothing identifying is set.
fn at_cli_meta(width: u32, height: u32) -> at_types::ImageMeta {
    at_types::ImageMeta {
        camera_make: None,
        camera_model: None,
        iso: None,
        exposure_time: None,
        f_number: None,
        focal_length: None,
        orientation: at_types::Orientation::default(),
        source_kind: at_types::SourceKind::DisplayReferred,
        color_space: at_types::ColorSpace::Rec2020,
        as_shot_wb: None,
        black_level: None,
        white_level: None,
        cfa_pattern: None,
        width,
        height,
        bit_depth: 8,
        has_icc: false,
        capture_datetime: None,
        exposure_baseline_ev: None,
    }
}

fn renderer_for(name: Option<&str>) -> Result<Box<dyn Renderer>, String> {
    match name.unwrap_or("identity") {
        "identity" => Ok(Box::new(Identity)),
        "cpu_ref" => Ok(Box::new(CpuRef)),
        other => Err(format!("unknown golden renderer `{other}`")),
    }
}

/// Repository root, resolved from the crate location so `just golden` works
/// from any working directory.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load_cases(root: &Path) -> Result<Vec<Case>, String> {
    let path = root.join("testdata/golden/cases.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let file: CaseFile =
        serde_json::from_str(&text).map_err(|e| format!("invalid {}: {e}", path.display()))?;
    if file.schema != 1 {
        return Err(format!("unsupported golden schema {}", file.schema));
    }
    Ok(file.cases)
}

/// Run every case. Returns the number of failures.
pub fn run(update: bool) -> Result<usize, String> {
    let root = repo_root();
    let cases = load_cases(&root)?;
    let mut failures = 0;
    let mut renderers: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();

    for case in &cases {
        let renderer = renderer_for(case.renderer.as_deref())?;
        let input_path = root.join(&case.input);
        let expected_path = root.join(&case.expected);
        let (width, height, rgb) =
            pngio::load_rgb8(&input_path).map_err(|e| format!("{}: {e}", case.name))?;
        let rendered = renderer
            .render(width, height, &rgb)
            .map_err(|e| format!("{}: {e}", case.name))?;

        if update {
            pngio::save_rgb8(&expected_path, width, height, &rendered)
                .map_err(|e| format!("{}: {e}", case.name))?;
            println!(
                "UPDATE {} ({}x{}, renderer {})",
                case.name,
                width,
                height,
                renderer.name()
            );
            continue;
        }
        renderers.insert(renderer.name());

        let (ew, eh, expected) = match pngio::load_rgb8(&expected_path) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("FAIL {}: {e} (run `just golden-update`)", case.name);
                failures += 1;
                continue;
            }
        };
        if (ew, eh) != (width, height) {
            eprintln!(
                "FAIL {}: expected {ew}x{eh}, rendered {width}x{height}",
                case.name
            );
            failures += 1;
            continue;
        }
        let max_diff = rendered
            .iter()
            .zip(&expected)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap_or(0);
        if max_diff > case.max_abs_diff {
            eprintln!(
                "FAIL {}: max channel diff {max_diff} > {} (renderer {})",
                case.name,
                case.max_abs_diff,
                renderer.name()
            );
            failures += 1;
        } else {
            println!(
                "ok   {} ({}x{}, max diff {max_diff}, renderer {})",
                case.name,
                width,
                height,
                renderer.name()
            );
        }
    }

    let names: Vec<&str> = renderers.into_iter().collect();
    println!(
        "golden: {} cases, {} failed (renderers {})",
        cases.len(),
        failures,
        names.join(", ")
    );
    Ok(failures)
}
