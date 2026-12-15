//! RAW decoding (docs/02 §1, docs/01 D2).
//!
//! Responsibilities:
//! - [`RawBackend`] — the trait every decoder implements.
//! - [`LibRawBackend`] — LibRaw via our own `libraw-sys` build and a narrow C
//!   shim (P0-7), with demosaic packs **disabled** (they are GPL) and a
//!   build-config test that asserts it.
//! - `NativeBackend` — own Bayer path, Phase 7, enabled only after parity
//!   passes.
//!
//! This crate is one of the three allowed to contain `unsafe` (FFI boundary).
//! Every `unsafe` block carries a `// SAFETY:` comment, and the wrapper returns
//! `Result` — it never panics across FFI (CLAUDE.md §5b, §6 rule 7).

#![deny(unsafe_op_in_unsafe_fn)]

mod error;
mod ffi;
mod libraw;

pub use error::RawError;
pub use libraw::{LIBRAW_VERSION_PIN, LibRawBackend, OutputParams};

use std::path::Path;

pub use at_types::DecodedImage;

/// Options for one decode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DecodeOptions {
    /// Decode at half resolution. Used for previews and analysis proxies
    /// (docs/03 §3.1); export always decodes full size.
    pub half_size: bool,
}

/// A decoder for one family of RAW formats.
pub trait RawBackend {
    /// Decode `path` into scene-linear Rec.2020 f32.
    ///
    /// Returns [`RawError`] for unsupported, corrupt or truncated input; it
    /// never panics, because every decoder path is fuzzed (CLAUDE.md §6
    /// rule 7).
    fn decode(&self, path: &Path, opts: DecodeOptions) -> Result<DecodedImage, RawError>;
}
