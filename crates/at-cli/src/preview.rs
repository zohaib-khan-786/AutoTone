//! `dump-preview`: decode a RAW at half size and write an 8-bit sRGB-encoded
//! PNG for eyeballing.
//!
//! This is a developer tool, not the product render path: it applies one fixed
//! exposure scale and the sRGB OETF, with no tone curve, white balance tuning
//! or colour-space conversion. Preview and export reach colour management in
//! P1-2/P1-7; until then this command only proves the decoder produces
//! plausible pixels (docs/03 §3).

use std::path::Path;

use at_raw::{DecodeOptions, LibRawBackend, RawBackend, RawError};

use crate::pngio;

/// Fixed exposure scale: `+1 EV`. It is deliberately constant so two dumps of
/// the same file are comparable; it is not an auto exposure.
pub const PREVIEW_EXPOSURE_EV: f32 = 1.0;

/// sRGB OETF (IEC 61966-2-1), the same piecewise curve as `at-color`.
fn srgb_oetf(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.003_130_8 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// Decode `input` at half size and write `output` as an 8-bit RGB PNG.
///
/// Returns the decoded geometry so the caller can report it.
pub fn dump_preview(input: &Path, output: &Path) -> Result<(u32, u32), String> {
    let image = LibRawBackend::new()
        .decode(input, DecodeOptions { half_size: true })
        .map_err(format_raw_error)?;

    let gain = PREVIEW_EXPOSURE_EV.exp2();
    let mut rgb = Vec::with_capacity(image.pixels.len());
    for &linear in &image.pixels {
        // Exposure in linear light, then the OETF, then 8-bit quantisation.
        let encoded = srgb_oetf(linear * gain);
        rgb.push((encoded * 255.0 + 0.5).clamp(0.0, 255.0) as u8);
    }

    pngio::save_rgb8(output, image.width, image.height, &rgb)?;
    Ok((image.width, image.height))
}

fn format_raw_error(err: RawError) -> String {
    // Error text already avoids the path (CLAUDE.md §6 rule 3); the caller
    // prints the path it was given.
    format!("decode failed: {err}")
}
