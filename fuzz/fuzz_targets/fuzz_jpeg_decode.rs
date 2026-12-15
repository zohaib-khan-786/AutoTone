//! Fuzz target: the `at-io` decoders (JPEG, PNG, TIFF) must never panic,
//! abort or return a non-finite pixel on corrupt input (CLAUDE.md §6 rule 7,
//! docs/09 §7).
//!
//! `at-io` also reads ICC profiles and sidecars; those have their own targets.

#![no_main]

use std::path::PathBuf;

use at_io::decode_file;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.is_empty() {
        return;
    }

    // Pick the container from the magic bytes so all three paths are reached.
    let ext = if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if data.starts_with(&[0xFF, 0xD8]) {
        "jpg"
    } else if data.starts_with(b"II*\0") || data.starts_with(b"MM\0*") {
        "tif"
    } else {
        "jpg"
    };

    let path = unique_path(ext);
    if std::fs::write(&path, data).is_err() {
        return;
    }
    let result = decode_file(&path);
    let _ = std::fs::remove_file(&path);

    if let Ok(image) = result {
        assert_eq!(image.pixels.len(), image.sample_count());
        assert!(
            image
                .pixels
                .iter()
                .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
        );
    }
});

fn unique_path(ext: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("at-io-fuzz-{}-{n}.{ext}", std::process::id()))
}
