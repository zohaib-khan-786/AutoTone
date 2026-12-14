//! Fuzz target: the LibRaw wrapper must never panic, abort or read out of
//! bounds on corrupt input (CLAUDE.md §6 rule 7, docs/09 §7).
//!
//! LibRaw opens files, not buffers, so the input is written to a temporary
//! file first. The extension follows the first bytes where possible, because
//! the demuxer uses it for format hints; otherwise `.dng` is used, the most
//! permissive container.

#![no_main]

use std::path::PathBuf;

use at_raw::{DecodeOptions, LibRawBackend, RawBackend};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Empty input cannot reach the parser in a useful way; LibRaw rejects it.
    if data.is_empty() {
        return;
    }

    let ext = if data.starts_with(b"II*\0") || data.starts_with(b"MM\0*") {
        "tif"
    } else if data.starts_with(b"FUJIFILM") {
        "raf"
    } else if data.len() > 8 && &data[4..8] == b"ftyp" {
        "cr3"
    } else {
        "dng"
    };

    let path = unique_path(ext);
    if std::fs::write(&path, data).is_err() {
        return;
    }
    let result = LibRawBackend::new().decode(&path, DecodeOptions::default());
    let _ = std::fs::remove_file(&path);

    if let Ok(image) = result {
        // A successful decode must still be sane: no NaN/Inf, in-range samples,
        // and a buffer length that matches the geometry.
        assert_eq!(image.pixels.len(), image.sample_count());
        assert!(image.pixels.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
    }
});

/// A process-unique path; the fuzzer runs one input per process call pattern,
/// and collisions only cost a failed write, which the target ignores.
fn unique_path(ext: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("at-fuzz-{}-{n}.{ext}", std::process::id()))
}
