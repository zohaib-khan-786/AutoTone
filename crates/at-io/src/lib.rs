//! Image input/output (docs/02 §1, docs/12 P1-1).
//!
//! - [`decode::decode_file`] reads JPEG, PNG and TIFF into scene-linear
//!   Rec.2020 f32 (docs/03 §3.2).
//! - [`encode::encode_file`] writes JPEG, PNG and TIFF, copying the source's
//!   ICC and EXIF container segments for JPEG and PNG.
//! - [`sidecar`] is the `*.atedit.json` edit document (docs/02 §10).
//!
//! Not here yet, tracked for P1-7: ICC application (profiles are preserved but
//! sRGB is assumed), TIFF metadata copy, 16-bit export, dithering.

#![forbid(unsafe_code)]

pub mod decode;
pub mod encode;
mod error;
mod meta;
mod pixels;
mod preserve;
pub mod sidecar;

pub use decode::{Format, decode_file};
pub use encode::{EncodeOptions, encode_file};
pub use error::IoError;
pub use sidecar::{Mode, ParamState, SIDECAR_SCHEMA, Sidecar, SourceRef, source_ref};
