//! EXIF → `ImageMeta` mapping for display-referred files.

use at_types::{ImageMeta, Orientation};

/// Copy the fields we use from an EXIF block. Unknown or malformed fields are
/// ignored: metadata must never make a decode fail.
pub fn metadata_from_exif(exif: &exif::Exif, meta: &mut ImageMeta) {
    use exif::{Tag, Value};

    let text = |tag: Tag| {
        exif.get_field(tag, exif::In::PRIMARY)
            .map(|f| f.display_value().to_string())
    };
    meta.camera_make = text(Tag::Make);
    meta.camera_model = text(Tag::Model);

    let uint = |tag: Tag| {
        exif.get_field(tag, exif::In::PRIMARY)
            .and_then(|f| f.value.get_uint(0))
    };
    meta.iso = uint(Tag::PhotographicSensitivity);

    let rational = |tag: Tag| {
        exif.get_field(tag, exif::In::PRIMARY)
            .and_then(|f| match f.value {
                Value::Rational(ref v) if !v.is_empty() => {
                    let r = &v[0];
                    (r.denom != 0).then(|| r.num as f32 / r.denom as f32)
                }
                _ => None,
            })
    };
    meta.exposure_time = rational(Tag::ExposureTime);
    meta.f_number = rational(Tag::FNumber);
    meta.focal_length = rational(Tag::FocalLength);

    if let Some(code) = uint(Tag::Orientation) {
        meta.orientation = orientation_from_exif(code);
    }

    if let Some(text) = text(Tag::DateTimeOriginal) {
        let text = text.trim().to_owned();
        if !text.is_empty() {
            meta.capture_datetime = Some(text);
        }
    }
}

/// EXIF orientation 1..=8; unknown codes fall back to `TopLeft`.
fn orientation_from_exif(code: u32) -> Orientation {
    match code {
        2 => Orientation::TopLeftMirrored,
        3 => Orientation::BottomRight,
        4 => Orientation::BottomRightMirrored,
        5 => Orientation::Transpose,
        6 => Orientation::Rotate90Cw,
        7 => Orientation::Transverse,
        8 => Orientation::Rotate270Cw,
        _ => Orientation::TopLeft,
    }
}
