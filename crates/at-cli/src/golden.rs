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

/// The only renderer registered today (P0-8).
pub struct Identity;

impl Renderer for Identity {
    fn name(&self) -> &'static str {
        "identity"
    }

    fn render(&self, _width: u32, _height: u32, rgb: &[u8]) -> Result<Vec<u8>, String> {
        Ok(rgb.to_vec())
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
    let renderer = Identity;
    let mut failures = 0;

    for case in &cases {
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
            println!("UPDATE {} ({}x{})", case.name, width, height);
            continue;
        }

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

    println!(
        "golden: {} cases, {} failed (renderer {})",
        cases.len(),
        failures,
        renderer.name()
    );
    Ok(failures)
}
