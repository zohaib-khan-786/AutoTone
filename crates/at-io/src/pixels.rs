//! Display-referred ↔ working-space conversion (docs/03 §3.2).
//!
//! Encoded sRGB values are EOTF-decoded, transformed sRGB → XYZ → linear
//! Rec.2020 (matrices computed by `at-color`), and back on encode. The ICC
//! profile is preserved as a container segment but is not applied yet; a
//! non-sRGB profile therefore gets the sRGB assumption and is flagged in
//! `ImageMeta::color_space` as `Unknown`.

use at_color::{REC2020, SRGB, decode_srgb, encode_srgb};
use at_types::{DecodedImage, ImageMeta};

/// Assumed input space for containers we do not colour-manage yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputSpace {
    /// sRGB / Rec.709 primaries with the sRGB transfer function.
    Srgb,
}

fn input_to_xyz(space: InputSpace) -> at_color::Mat3 {
    match space {
        InputSpace::Srgb => SRGB.rgb_to_xyz(),
    }
    .unwrap_or(at_color::Mat3::IDENTITY)
}

fn xyz_to_rec2020() -> at_color::Mat3 {
    REC2020.xyz_to_rgb().unwrap_or(at_color::Mat3::IDENTITY)
}

/// Convert encoded RGB8 samples of `space` to linear Rec.2020 f32.
pub fn rgb8_to_linear(
    width: u32,
    height: u32,
    rgb: &[u8],
    space: InputSpace,
    meta: ImageMeta,
) -> DecodedImage {
    let to_xyz = input_to_xyz(space);
    let to_working = xyz_to_rec2020();
    let mut pixels = Vec::with_capacity(rgb.len());
    for chunk in rgb.as_chunks::<3>().0 {
        let encoded = [
            f32::from(chunk[0]) / 255.0,
            f32::from(chunk[1]) / 255.0,
            f32::from(chunk[2]) / 255.0,
        ];
        let linear: [f32; 3] = [
            decode_srgb(encoded[0]),
            decode_srgb(encoded[1]),
            decode_srgb(encoded[2]),
        ];
        let xyz = to_xyz.apply(linear);
        pixels.extend_from_slice(&to_working.apply(xyz));
    }
    DecodedImage {
        pixels,
        width,
        height,
        meta,
    }
}

/// Convert 16-bit encoded RGB samples of `space` to linear Rec.2020 f32.
pub fn rgb16_to_linear(
    width: u32,
    height: u32,
    rgb: &[u16],
    space: InputSpace,
    meta: ImageMeta,
) -> DecodedImage {
    let to_xyz = input_to_xyz(space);
    let to_working = xyz_to_rec2020();
    let scale = 1.0 / 65535.0;
    let mut pixels = Vec::with_capacity(rgb.len());
    for chunk in rgb.as_chunks::<3>().0 {
        let linear: [f32; 3] = [
            decode_srgb(f32::from(chunk[0]) * scale),
            decode_srgb(f32::from(chunk[1]) * scale),
            decode_srgb(f32::from(chunk[2]) * scale),
        ];
        let xyz = to_xyz.apply(linear);
        pixels.extend_from_slice(&to_working.apply(xyz));
    }
    DecodedImage {
        pixels,
        width,
        height,
        meta,
    }
}

/// Convert a linear Rec.2020 image back to encoded sRGB RGB8.
pub fn linear_to_rgb8(image: &DecodedImage) -> Vec<u8> {
    let to_xyz = REC2020.rgb_to_xyz().unwrap_or(at_color::Mat3::IDENTITY);
    let to_rgb = SRGB.xyz_to_rgb().unwrap_or(at_color::Mat3::IDENTITY);
    let mut out = Vec::with_capacity(image.pixels.len());
    for chunk in image.pixels.as_chunks::<3>().0 {
        let xyz = to_xyz.apply([chunk[0], chunk[1], chunk[2]]);
        let rgb = to_rgb.apply(xyz);
        for v in rgb {
            out.push((encode_srgb(v).clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
    }
    out
}
