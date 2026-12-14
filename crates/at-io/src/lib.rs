//! Image file I/O (docs/02 §1, docs/01 D15).
//!
//! Responsibilities:
//! - Decode/encode JPEG, PNG, TIFF 8/16-bit, WebP; HEIC/AVIF via platform
//!   decoders (never bundle HEVC).
//! - Preserve ICC and EXIF through round trips.
//! - Read/write the `*.atedit.json` sidecar, including schema migration tests
//!   (docs/02 §10).
//!
//! Approved crates only (docs/01 approval table): `zune-jpeg`, `mozjpeg`,
//! `jpeg-encoder`, `png`, `tiff`, `kamadak-exif`, `img-parts`.

#![forbid(unsafe_code)]
