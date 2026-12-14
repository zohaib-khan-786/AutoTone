//! Minimal 8-bit PNG read/write for the developer tools (`dump-preview`,
//! `golden`). The product I/O path lands in `at-io` (P1-1) with ICC, EXIF and
//! 16-bit support; this module only handles the RGB8 charts and previews.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

/// Load an 8-bit PNG as interleaved RGB. Gray is expanded, alpha is dropped.
pub fn load_rgb8(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let file = File::open(path).map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("cannot read PNG header: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size().unwrap_or(0)];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("cannot decode PNG: {e}"))?;
    if info.bit_depth != png::BitDepth::Eight {
        return Err(format!(
            "only 8-bit PNG is supported, got {:?}",
            info.bit_depth
        ));
    }
    let data = &buf[..info.buffer_size()];
    let pixels = match info.color_type {
        png::ColorType::Rgb => data.to_vec(),
        png::ColorType::Rgba => data
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g]).collect(),
        png::ColorType::GrayscaleAlpha => data
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0]])
            .collect(),
        other => return Err(format!("unsupported PNG colour type {other:?}")),
    };
    Ok((info.width, info.height, pixels))
}

/// Write interleaved RGB8 as a PNG, creating parent directories.
pub fn save_rgb8(path: &Path, width: u32, height: u32, pixels: &[u8]) -> Result<(), String> {
    let expected = width as usize * height as usize * 3;
    if pixels.len() != expected {
        return Err(format!(
            "pixel buffer is {} bytes, expected {expected}",
            pixels.len()
        ));
    }
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let file = File::create(path).map_err(|e| format!("cannot create output: {e}"))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("cannot write PNG header: {e}"))?;
    writer
        .write_image_data(pixels)
        .map_err(|e| format!("cannot write PNG data: {e}"))
}
