//! Decode JPEG, PNG and TIFF into linear Rec.2020 f32 (docs/03 §3.2).

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use at_types::{CfaPattern, ColorSpace, ImageMeta, Orientation, SourceKind};

use crate::error::IoError;
use crate::meta::metadata_from_exif;
use crate::pixels::{InputSpace, rgb8_to_linear, rgb16_to_linear};

/// Container format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// JPEG (baseline and progressive).
    Jpeg,
    /// PNG, 8 or 16 bit.
    Png,
    /// TIFF, 8 or 16 bit RGB/gray.
    Tiff,
}

impl Format {
    /// Detect from the file extension. The container magic is validated when
    /// decoding, so a wrong extension fails as corrupt, never panics.
    pub fn from_path(path: &Path) -> Result<Self, IoError> {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref()
        {
            Some("jpg" | "jpeg") => Ok(Format::Jpeg),
            Some("png") => Ok(Format::Png),
            Some("tif" | "tiff") => Ok(Format::Tiff),
            _ => Err(IoError::Unsupported(
                "expected a .jpg, .jpeg, .png, .tif or .tiff file".to_owned(),
            )),
        }
    }
}

/// Decode a display-referred image file.
///
/// Pixels are EOTF-decoded, converted to linear Rec.2020 f32 and normalised to
/// `[0, 1]` white. A non-sRGB ICC profile is preserved in the container but not
/// applied yet, so `meta.color_space` reports `Srgb` (the assumption).
pub fn decode_file(path: &Path) -> Result<at_types::DecodedImage, IoError> {
    let format = Format::from_path(path)?;
    match format {
        Format::Jpeg => decode_jpeg(path),
        Format::Png => decode_png(path),
        Format::Tiff => decode_tiff(path),
    }
}

fn base_meta(width: u32, height: u32, bit_depth: u8) -> ImageMeta {
    ImageMeta {
        camera_make: None,
        camera_model: None,
        iso: None,
        exposure_time: None,
        f_number: None,
        focal_length: None,
        orientation: Orientation::TopLeft,
        source_kind: SourceKind::DisplayReferred,
        color_space: ColorSpace::Srgb,
        as_shot_wb: None,
        black_level: None,
        white_level: None,
        cfa_pattern: Some(CfaPattern::Other),
        width,
        height,
        bit_depth,
        has_icc: false,
        capture_datetime: None,
        exposure_baseline_ev: None,
    }
}

fn decode_jpeg(path: &Path) -> Result<at_types::DecodedImage, IoError> {
    let file = File::open(path).map_err(|e| IoError::Io(e.to_string()))?;
    let mut reader = BufReader::new(file);
    let mut decoder = zune_jpeg::JpegDecoder::new(&mut reader);
    decoder
        .decode_headers()
        .map_err(|e| IoError::Corrupt(e.to_string()))?;
    let rgb = decoder
        .decode()
        .map_err(|e| IoError::Corrupt(e.to_string()))?;
    let (width, height) = decoder
        .dimensions()
        .ok_or_else(|| IoError::Corrupt("JPEG has no dimensions".to_owned()))?;
    let components = decoder.info().map(|info| info.components).unwrap_or(3);
    let rgb = match components {
        1 => rgb.iter().flat_map(|&g| [g, g, g]).collect(),
        3 => rgb,
        other => {
            return Err(IoError::Unsupported(format!(
                "{other}-component JPEG output"
            )));
        }
    };

    let width = u32::try_from(width).map_err(|_| IoError::Corrupt("width overflow".to_owned()))?;
    let height =
        u32::try_from(height).map_err(|_| IoError::Corrupt("height overflow".to_owned()))?;
    let mut meta = base_meta(width, height, 8);
    if let Some(exif) = read_exif(path) {
        metadata_from_exif(&exif, &mut meta);
    }
    Ok(rgb8_to_linear(width, height, &rgb, InputSpace::Srgb, meta))
}

fn decode_png(path: &Path) -> Result<at_types::DecodedImage, IoError> {
    let file = File::open(path).map_err(|e| IoError::Io(e.to_string()))?;
    let decoder = png::Decoder::new(BufReader::new(file));
    let mut reader = decoder
        .read_info()
        .map_err(|e| IoError::Corrupt(e.to_string()))?;
    let mut buf = vec![0u8; reader.output_buffer_size().unwrap_or(0)];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| IoError::Corrupt(e.to_string()))?;
    let data = &buf[..info.buffer_size()];
    let bit_depth = match info.bit_depth {
        png::BitDepth::Eight => 8,
        png::BitDepth::Sixteen => 16,
        other => {
            return Err(IoError::Unsupported(format!("PNG bit depth {other:?}")));
        }
    };
    let mut meta = base_meta(info.width, info.height, bit_depth);
    meta.has_icc = crate::preserve::png_has_icc(path)?;

    if bit_depth == 16 {
        let samples: Vec<u16> = data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_be_bytes(*c))
            .collect();
        let rgb = expand_u16(&samples, info.color_type)?;
        Ok(rgb16_to_linear(
            info.width,
            info.height,
            &rgb,
            InputSpace::Srgb,
            meta,
        ))
    } else {
        let rgb = expand_u8(data, info.color_type)?;
        Ok(rgb8_to_linear(
            info.width,
            info.height,
            &rgb,
            InputSpace::Srgb,
            meta,
        ))
    }
}

fn expand_u8(data: &[u8], color: png::ColorType) -> Result<Vec<u8>, IoError> {
    Ok(match color {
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
        other => return Err(IoError::Unsupported(format!("PNG colour type {other:?}"))),
    })
}

fn expand_u16(data: &[u16], color: png::ColorType) -> Result<Vec<u16>, IoError> {
    Ok(match color {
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
        other => return Err(IoError::Unsupported(format!("PNG colour type {other:?}"))),
    })
}

fn decode_tiff(path: &Path) -> Result<at_types::DecodedImage, IoError> {
    let file = File::open(path).map_err(|e| IoError::Io(e.to_string()))?;
    let mut decoder = tiff::decoder::Decoder::new(BufReader::new(file))
        .map_err(|e| IoError::Corrupt(e.to_string()))?;
    let (width, height) = decoder
        .dimensions()
        .map_err(|e| IoError::Corrupt(e.to_string()))?;
    let color = decoder
        .colortype()
        .map_err(|e| IoError::Corrupt(e.to_string()))?;
    let mut meta = base_meta(width, height, 8);
    // A TIFF container can carry EXIF, but our decoder does not read its
    // metadata yet; `kamadak-exif` support for TIFF is a P1-7 follow-up.
    let result = decoder
        .read_image()
        .map_err(|e| IoError::Corrupt(e.to_string()))?;
    use tiff::decoder::DecodingResult as R;
    match (result, color) {
        (R::U8(data), tiff::ColorType::RGB(8)) => {
            meta.bit_depth = 8;
            Ok(rgb8_to_linear(width, height, &data, InputSpace::Srgb, meta))
        }
        (R::U8(data), tiff::ColorType::Gray(8)) => {
            let rgb: Vec<u8> = data.iter().flat_map(|&g| [g, g, g]).collect();
            Ok(rgb8_to_linear(width, height, &rgb, InputSpace::Srgb, meta))
        }
        (R::U16(data), tiff::ColorType::RGB(16)) => {
            meta.bit_depth = 16;
            Ok(rgb16_to_linear(
                width,
                height,
                &data,
                InputSpace::Srgb,
                meta,
            ))
        }
        (R::U16(data), tiff::ColorType::Gray(16)) => {
            let rgb: Vec<u16> = data.iter().flat_map(|&g| [g, g, g]).collect();
            Ok(rgb16_to_linear(width, height, &rgb, InputSpace::Srgb, meta))
        }
        (_, other) => Err(IoError::Unsupported(format!("TIFF colour type {other:?}"))),
    }
}

/// Read EXIF from a JPEG or TIFF container. `None` when absent or unreadable.
fn read_exif(path: &Path) -> Option<exif::Exif> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    exif::Reader::new().read_from_container(&mut reader).ok()
}
