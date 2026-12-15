//! Encoded ↔ linear conversion (docs/03 §3.2).
//!
//! Decode: encoded samples → (embedded ICC profile, or sRGB when absent) →
//! linear Rec.2020 D65 f32. Encode: the exact inverse, back into the same
//! profile, so an exported file keeps its colour meaning and its ICC tag.

use at_types::{DecodedImage, ImageMeta};

use crate::icc::{IccProfile, linear_to_srgb, srgb_to_linear};

/// Convert one encoded RGB triple to linear Rec.2020.
fn to_linear(encoded: [f32; 3], profile: Option<&IccProfile>) -> [f32; 3] {
    match profile {
        Some(profile) => profile.to_linear(encoded),
        None => srgb_to_linear(encoded),
    }
}

/// Convert one linear Rec.2020 triple to encoded RGB in `profile` (sRGB when
/// `None`).
pub fn from_linear(linear: [f32; 3], profile: Option<&IccProfile>) -> [f32; 3] {
    match profile {
        Some(profile) => profile.from_linear(linear),
        None => linear_to_srgb(linear),
    }
}

/// Convert 8-bit encoded RGB samples to linear Rec.2020 f32.
pub fn rgb8_to_linear(
    width: u32,
    height: u32,
    rgb: &[u8],
    profile: Option<&IccProfile>,
    meta: ImageMeta,
) -> DecodedImage {
    let mut pixels = Vec::with_capacity(rgb.len());
    for chunk in rgb.as_chunks::<3>().0 {
        let encoded = [
            f32::from(chunk[0]) / 255.0,
            f32::from(chunk[1]) / 255.0,
            f32::from(chunk[2]) / 255.0,
        ];
        pixels.extend_from_slice(&to_linear(encoded, profile));
    }
    DecodedImage {
        pixels,
        width,
        height,
        meta,
    }
}

/// Convert 16-bit encoded RGB samples to linear Rec.2020 f32.
pub fn rgb16_to_linear(
    width: u32,
    height: u32,
    rgb: &[u16],
    profile: Option<&IccProfile>,
    meta: ImageMeta,
) -> DecodedImage {
    let scale = 1.0 / 65535.0;
    let mut pixels = Vec::with_capacity(rgb.len());
    for chunk in rgb.as_chunks::<3>().0 {
        let encoded = [
            f32::from(chunk[0]) * scale,
            f32::from(chunk[1]) * scale,
            f32::from(chunk[2]) * scale,
        ];
        pixels.extend_from_slice(&to_linear(encoded, profile));
    }
    DecodedImage {
        pixels,
        width,
        height,
        meta,
    }
}

/// Convert a linear Rec.2020 image back to 8-bit encoded RGB in `profile`.
pub fn linear_to_rgb8(image: &DecodedImage, profile: Option<&IccProfile>) -> Vec<u8> {
    let mut out = Vec::with_capacity(image.pixels.len());
    for chunk in image.pixels.as_chunks::<3>().0 {
        let encoded = from_linear([chunk[0], chunk[1], chunk[2]], profile);
        for v in encoded {
            out.push((v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
    }
    out
}
