//! Encode linear Rec.2020 images to JPEG, PNG or TIFF, preserving the source's
//! ICC and EXIF container metadata for the same format.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use at_types::DecodedImage;

use crate::decode::Format;
use crate::error::IoError;
use crate::icc::{IccProfile, icc_to_png_iccp};
use crate::pixels::linear_to_rgb8;
use crate::preserve;

/// Encoding choices (docs/03 §F5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncodeOptions {
    /// Output container.
    pub format: Format,
    /// JPEG quality, 1..=100. Ignored for PNG and TIFF.
    pub jpeg_quality: u8,
    /// Copy the ICC and EXIF segments from `metadata_from` when the format
    /// supports it.
    pub preserve_metadata: bool,
}

impl Default for EncodeOptions {
    fn default() -> Self {
        Self {
            format: Format::Jpeg,
            jpeg_quality: 92,
            preserve_metadata: true,
        }
    }
}

/// Write `image` to `output`.
///
/// `metadata_from` is the file the pixels came from; its ICC/EXIF segments are
/// copied for JPEG and PNG. TIFF metadata copying is not implemented (P1-7).
pub fn encode_file(
    output: &Path,
    image: &DecodedImage,
    opts: &EncodeOptions,
    metadata_from: Option<&Path>,
) -> Result<(), IoError> {
    if metadata_from == Some(output) {
        return Err(IoError::Io(
            "output would overwrite the metadata source".to_owned(),
        ));
    }
    let profile = output_profile(opts, metadata_from)?;
    let rgb = linear_to_rgb8(image, profile.as_ref());
    match opts.format {
        Format::Jpeg => encode_jpeg(output, image, &rgb, opts, metadata_from, profile.as_ref()),
        Format::Png => encode_png(output, image, &rgb, opts, metadata_from, profile.as_ref()),
        Format::Tiff => encode_tiff(output, image, &rgb),
    }
}

/// The profile we encode into: the source's own profile when it is present
/// and supported (so the ICC tag stays true), otherwise sRGB (untagged).
fn output_profile(
    opts: &EncodeOptions,
    metadata_from: Option<&Path>,
) -> Result<Option<IccProfile>, IoError> {
    if !opts.preserve_metadata {
        return Ok(None);
    }
    let Some(source) = metadata_from else {
        return Ok(None);
    };
    let raw = match Format::from_path(source) {
        Ok(Format::Jpeg) => {
            let payloads: Vec<Vec<u8>> = preserve::jpeg_preserved_segments(source)?
                .into_iter()
                .filter(|(marker, _)| *marker == 2)
                .map(|(_, payload)| payload)
                .collect();
            crate::icc::icc_from_app2(&payloads)?
        }
        Ok(Format::Png) => preserve::png_icc(source)?,
        _ => None,
    };
    raw.map(|raw| IccProfile::parse(&raw)).transpose()
}

fn encode_jpeg(
    output: &Path,
    image: &DecodedImage,
    rgb: &[u8],
    opts: &EncodeOptions,
    metadata_from: Option<&Path>,
    profile: Option<&IccProfile>,
) -> Result<(), IoError> {
    let width = u16::try_from(image.width)
        .map_err(|_| IoError::Unsupported("image is wider than 65535 px".to_owned()))?;
    let height = u16::try_from(image.height)
        .map_err(|_| IoError::Unsupported("image is taller than 65535 px".to_owned()))?;
    let quality = opts.jpeg_quality.clamp(1, 100);
    let mut encoded = Vec::new();
    {
        let mut encoder = jpeg_encoder::Encoder::new(&mut encoded, quality);
        if opts.preserve_metadata
            && let Some(source) = metadata_from
            && Format::from_path(source).ok() == Some(Format::Jpeg)
        {
            for (marker, payload) in preserve::jpeg_preserved_segments(source)? {
                // ICC is written from the profile we converted into, below.
                if marker == 2 {
                    continue;
                }
                encoder
                    .add_app_segment(marker, payload)
                    .map_err(|e| IoError::Corrupt(e.to_string()))?;
            }
        }
        if let Some(profile) = profile {
            encoder
                .add_icc_profile(&profile.raw)
                .map_err(|e| IoError::Corrupt(e.to_string()))?;
        }
        encoder
            .encode(rgb, width, height, jpeg_encoder::ColorType::Rgb)
            .map_err(|e| IoError::Corrupt(e.to_string()))?;
    }
    std::fs::write(output, encoded).map_err(|e| IoError::Io(e.to_string()))
}

fn encode_png(
    output: &Path,
    image: &DecodedImage,
    rgb: &[u8],
    opts: &EncodeOptions,
    metadata_from: Option<&Path>,
    profile: Option<&IccProfile>,
) -> Result<(), IoError> {
    let file = File::create(output).map_err(|e| IoError::Io(e.to_string()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), image.width, image.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| IoError::Corrupt(e.to_string()))?;

    if let Some(profile) = profile {
        writer
            .write_chunk(
                png::chunk::ChunkType(*b"iCCP"),
                &icc_to_png_iccp(&profile.raw),
            )
            .map_err(|e| IoError::Corrupt(e.to_string()))?;
    }
    if opts.preserve_metadata
        && let Some(source) = metadata_from
        && Format::from_path(source).ok() == Some(Format::Png)
        && let Some(exif) = preserve::png_exif(source)?
    {
        writer
            .write_chunk(png::chunk::ChunkType(*b"eXIf"), &exif)
            .map_err(|e| IoError::Corrupt(e.to_string()))?;
    }
    writer
        .write_image_data(rgb)
        .map_err(|e| IoError::Corrupt(e.to_string()))
}

fn encode_tiff(output: &Path, image: &DecodedImage, rgb: &[u8]) -> Result<(), IoError> {
    let file = File::create(output).map_err(|e| IoError::Io(e.to_string()))?;
    let mut encoder = tiff::encoder::TiffEncoder::new(BufWriter::new(file))
        .map_err(|e| IoError::Corrupt(e.to_string()))?;
    encoder
        .write_image::<tiff::encoder::colortype::RGB8>(image.width, image.height, rgb)
        .map_err(|e| IoError::Corrupt(e.to_string()))
}
