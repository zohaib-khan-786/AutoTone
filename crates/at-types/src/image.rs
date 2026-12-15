//! The decoded-image container shared by every decoder (docs/02 §2).

use crate::ImageMeta;

/// A decoded image in the engine's working space.
///
/// `pixels` is interleaved RGB, scene-linear Rec.2020, f32, one sample per
/// channel. For a RAW source the values are normalised so the sensor's white
/// level maps to 1.0 (docs/03 §3.1); for a display-referred source the samples
/// are EOTF-decoded and converted into Rec.2020 (docs/03 §3.2).
#[derive(Clone, Debug, PartialEq)]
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
