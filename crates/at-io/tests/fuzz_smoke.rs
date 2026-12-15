//! Stable-toolchain smoke run over the `at-io` fuzz seeds (docs/09 §7).
//!
//! libFuzzer needs nightly and Linux/macOS; this is the Windows / stable
//! equivalent for the decoders, the ICC reader and the sidecar parser. Every
//! generated seed is parsed once and must return a clean `Err` or a valid
//! result. A panic fails the test, which is the regression signal a crash
//! artifact would give.
//!
//! Seeds are derived by `just fuzz-seeds` into gitignored `testdata/fuzz/io/`;
//! when they are absent the test skips.

use std::path::{Path, PathBuf};

use at_io::{IccProfile, Sidecar, decode_file};

fn seed_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/fuzz/io")
}

fn seeds(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    out.sort();
    out
}

#[test]
fn every_io_seed_is_rejected_cleanly_or_decodes_to_valid_pixels() {
    let dir = seed_dir();
    let seeds = seeds(&dir);
    if seeds.is_empty() {
        eprintln!(
            "skip: no seeds in {} (run `just fuzz-seeds` first)",
            dir.display()
        );
        return;
    }

    let mut decoded = 0;
    let mut rejected = 0;
    let mut profiles = 0;
    let mut sidecars = 0;

    for seed in &seeds {
        let ext = seed
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        match ext.as_str() {
            "jpg" | "jpeg" | "png" | "tif" | "tiff" => match decode_file(seed) {
                Ok(image) => {
                    assert_eq!(
                        image.pixels.len(),
                        image.sample_count(),
                        "{}: buffer length",
                        seed.display()
                    );
                    assert!(
                        image
                            .pixels
                            .iter()
                            .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
                        "{}: decoded outside [0, 1] or non-finite",
                        seed.display()
                    );
                    decoded += 1;
                }
                Err(_) => rejected += 1,
            },
            "icc" => {
                let bytes = std::fs::read(seed).expect("read seed");
                if let Ok(profile) = IccProfile::parse(&bytes) {
                    for sample in [[0.0, 0.0, 0.0], [1.0, 1.0, 1.0], [0.3, 0.6, 0.9]] {
                        let linear = profile.to_linear(sample);
                        assert!(
                            linear.iter().all(|v| v.is_finite()),
                            "{}: non-finite conversion",
                            seed.display()
                        );
                    }
                    profiles += 1;
                } else {
                    rejected += 1;
                }
            }
            "json" => {
                let bytes = std::fs::read(seed).expect("read seed");
                let text = String::from_utf8_lossy(&bytes);
                match Sidecar::from_json(&text) {
                    Ok(sidecar) => {
                        let _ = sidecar.validate();
                        sidecars += 1;
                    }
                    Err(_) => rejected += 1,
                }
            }
            other => panic!("{}: unexpected seed extension {other}", seed.display()),
        }
    }

    assert_eq!(
        decoded + rejected + profiles + sidecars,
        seeds.len(),
        "every seed must be classified"
    );
    eprintln!(
        "io fuzz smoke: {} seeds, {decoded} images decoded, {profiles} profiles parsed, \
         {sidecars} sidecars parsed, {rejected} rejected",
        seeds.len()
    );
}
