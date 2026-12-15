//! Image input/output (docs/02 §1, docs/12 P1-1).
//!
//! - [`decode::decode_file`] reads JPEG, PNG and TIFF into scene-linear
//!   Rec.2020 f32 (docs/03 §3.2).
//! - [`encode::encode_file`] writes JPEG, PNG and TIFF, converting back into
//!   the source's embedded ICC profile (or sRGB) and keeping EXIF.
//! - [`sidecar`] is the `*.atedit.json` edit document (docs/02 §10).
//!
//! ICC profiles with a 3×3 matrix and per-channel curves are applied on decode
//! and inverted on encode (docs/03 §3.2). LUT-based profiles are rejected with
//! a typed error. Not here yet, tracked for P1-7: TIFF metadata copy, 16-bit
//! export, dithering.

#![forbid(unsafe_code)]

pub mod decode;
pub mod encode;
mod error;
mod icc;
mod meta;
mod pixels;
mod preserve;
pub mod sidecar;

pub use decode::{Format, decode_file};
pub use encode::{EncodeOptions, encode_file};
pub use error::IoError;
pub use icc::IccProfile;
pub use sidecar::{Mode, ParamState, SIDECAR_SCHEMA, Sidecar, SourceRef, source_ref};
