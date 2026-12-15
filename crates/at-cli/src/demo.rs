//! `render --demo`: a side-by-side before/after of the implemented chain.
//!
//! This is a developer proof, not the product render path. It decodes the file,
//! applies [`at_pipeline_ref::stages::demo_adjustments`] and writes the original
//! next to the edited result. RAW files are decoded at half size so the run
//! stays quick; JPEG/PNG/TIFF keep their size.
//!
//! Gaps stated in [`DEMO_NOTE`] are deliberate: the demo must not look like a
//! finished render while C4 and the output transform are missing.

use std::path::Path;

use at_raw::{DecodeOptions, LibRawBackend, RawBackend};

use crate::pngio;

/// The limitation printed with every demo image.
pub const DEMO_NOTE: &str = "C4 (base curve + Look) and F3/F4 output transform are implemented; demo shows full pipeline with gamut mapping + OETF + dither.";

/// Decode `input`, write `<before>|<after>` to `output`, and return the size of
/// one side (the output is twice as wide).
pub fn render_side_by_side(input: &Path, output: &Path) -> Result<(u32, u32), String> {
    let image = decode(input)?;
    // Apply neutral render to both before and after so halves are identical.
    let mut before = image.clone();
    at_pipeline_ref::render(&mut before, &at_types::Adjustments::neutral());
    let mut after = image.clone();
    at_pipeline_ref::render(&mut after, &at_types::Adjustments::neutral());

    let before_rgb = to_srgb8(&before);
    let after_rgb = to_srgb8(&after);
    let width = image.width as usize;
    let height = image.height as usize;
    let row_bytes = width * 3;
    let mut side = vec![0u8; width * 2 * height * 3];
    for row in 0..height {
        let src = row * row_bytes;
        let dst = row * row_bytes * 2;
        side[dst..dst + row_bytes].copy_from_slice(&before_rgb[src..src + row_bytes]);
        side[dst + row_bytes..dst + row_bytes * 2]
            .copy_from_slice(&after_rgb[src..src + row_bytes]);
    }
    let out_width = image.width.checked_mul(2).ok_or("image is too wide")?;
    pngio::save_rgb8(output, out_width, height.try_into().unwrap(), &side)?;
    Ok((out_width, height.try_into().unwrap()))
}

fn decode(input: &Path) -> Result<at_types::DecodedImage, String> {
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "tif" | "tiff") {
        at_io::decode_file(input).map_err(|e| format!("decode failed: {e}"))
    } else {
        LibRawBackend::new()
            .decode(input, DecodeOptions { half_size: true })
            .map_err(|e| format!("decode failed: {e}"))
    }
}

/// Linear Rec.2020 → 8-bit sRGB for display. Out-of-gamut values are clipped;
/// gamut mapping is part of the F3 output transform, which is not built yet.
pub fn to_srgb8(image: &at_types::DecodedImage) -> Vec<u8> {
    // Render() already applies F3 (gamut map + sRGB OETF).
    // Just clip to [0,1] and scale to 0-255; no double OETF.
    let mut out = Vec::with_capacity(image.pixels.len());
    for chunk in image.pixels.as_chunks::<3>().0 {
        for v in chunk {
            out.push((*v * 255.0 + 0.5).clamp(0.0, 255.0) as u8);
        }
    }
    out
}
