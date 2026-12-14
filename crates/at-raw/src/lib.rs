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

use at_types::ImageMeta;

/// Options for one decode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DecodeOptions {
    /// Decode at half resolution. Used for previews and analysis proxies
    /// (docs/03 §3.1); export always decodes full size.
    pub half_size: bool,
}

/// A decoded image in the engine's working space.
///
/// `pixels` is interleaved RGB, scene-linear Rec.2020, f32, one sample per
/// channel. For a RAW source the values are normalised so the sensor's white
/// level maps to 1.0 (docs/03 §3.1).
#[derive(Clone, Debug)]
pub struct DecodedImage {
    /// Interleaved RGB, `width * height * 3` samples.
    pub pixels: Vec<f32>,
    /// Width in pixels, before any user crop or rotation.
    pub width: u32,
    /// Height in pixels, before any user crop or rotation.
    pub height: u32,
    /// Capture metadata. Never logged (CLAUDE.md §6 rule 3).
    pub meta: ImageMeta,
}

impl DecodedImage {
    /// Number of samples the pixel buffer must hold.
    pub fn sample_count(&self) -> usize {
        self.width as usize * self.height as usize * 3
    }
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
