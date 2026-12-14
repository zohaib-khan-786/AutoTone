//! Capture metadata — internal only, never logged.
//!
//! CLAUDE.md §6 rule 3 and docs/02 §4: make, model and capture datetime are
//! carried here because the pipeline and the sidecar need them, but **nothing
//! in this type may reach a log, a crash report or telemetry**. That is why
//! `Debug` is hand-written rather than derived — it prints geometry and capture
//! conditions and redacts everything identifying.

use serde::{Deserialize, Serialize};

/// EXIF orientation (1..8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Orientation {
    /// Rows top-to-bottom, columns left-to-right.
    #[default]
    TopLeft,
    /// Mirrored horizontally.
    TopLeftMirrored,
    /// Rotated 180 degrees.
    BottomRight,
    /// Mirrored vertically.
    BottomRightMirrored,
    /// EXIF 5: transposed (mirrored along the top-left/bottom-right diagonal).
    Transpose,
    /// EXIF 6: rotated 90 degrees clockwise.
    Rotate90Cw,
    /// EXIF 7: transversed (mirrored along the top-right/bottom-left diagonal).
    Transverse,
    /// EXIF 8: rotated 90 degrees counter-clockwise.
    Rotate270Cw,
}

impl Orientation {
    /// EXIF tag value 1..=8.
    pub fn exif_code(self) -> u8 {
        match self {
            Orientation::TopLeft => 1,
            Orientation::TopLeftMirrored => 2,
            Orientation::BottomRight => 3,
            Orientation::BottomRightMirrored => 4,
            Orientation::Transpose => 5,
            Orientation::Rotate90Cw => 6,
            Orientation::Transverse => 7,
            Orientation::Rotate270Cw => 8,
        }
    }
}

/// Whether the source is sensor data or an already-rendered image
/// (docs/02 §4, `source_kind`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceKind {
    /// Sensor data that still needs decoding and demosaic.
    #[default]
    Raw,
    /// Already display-referred (JPEG, TIFF, HEIC, PNG).
    DisplayReferred,
}

/// Colour space the decoded pixels are interpreted in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorSpace {
    /// IEC 61966-2-1, the default when no profile is present.
    #[default]
    Srgb,
    /// Wide-gamut display space.
    DisplayP3,
    /// Adobe RGB (1998).
    AdobeRgb,
    /// Rec. 2020, the working space of the pipeline (docs/03 §1).
    Rec2020,
    /// A profile we could not identify; treated as untagged.
    Unknown,
}

/// Colour filter array pattern of a RAW sensor, needed by demosaic (docs/03 D1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CfaPattern {
    /// Bayer 2x2, red at (0,0).
    BayerRGGB,
    /// Bayer 2x2, red at (0,1).
    BayerGRBG,
    /// Bayer 2x2, red at (1,0).
    BayerGBRG,
    /// Bayer 2x2, red at (1,1).
    BayerBGGR,
    /// Fuji X-Trans 6x6 (docs/09 §3).
    XTrans,
    /// Monochrome sensor, no colour filter.
    Mono,
    /// Anything else; the decoder must refuse or handle it explicitly.
    Other,
}

/// Capture metadata (docs/02 §4).
///
/// Make, model and capture datetime are stored because the sidecar and the
/// analysis stage need them, and are **redacted from `Debug`** so they cannot
/// leak into a log by accident. There is deliberately no filename, no GPS and
/// no host identifier anywhere in this type.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageMeta {
    /// Camera make, e.g. from EXIF. Never logged.
    pub camera_make: Option<String>,
    /// Camera model, e.g. from EXIF. Never logged.
    pub camera_model: Option<String>,
    /// ISO sensitivity when known; drives the noise model (docs/03 §B1).
    pub iso: Option<u32>,
    /// Exposure time in seconds when known.
    pub exposure_time: Option<f32>,
    /// Aperture as an f-number when known.
    pub f_number: Option<f32>,
    /// Focal length in millimetres when known.
    pub focal_length: Option<f32>,
    /// Orientation to apply before the pipeline runs.
    pub orientation: Orientation,
    /// Sensor data or an already-rendered image.
    pub source_kind: SourceKind,
    /// Colour space of the decoded pixels.
    pub color_space: ColorSpace,
    /// As-shot white-balance gains, `[r, g, b]`, when known.
    pub as_shot_wb: Option<[f32; 3]>,
    /// Sensor black level when known.
    pub black_level: Option<u32>,
    /// Sensor white level when known.
    pub white_level: Option<u32>,
    /// CFA pattern when `source_kind` is [`SourceKind::Raw`].
    pub cfa_pattern: Option<CfaPattern>,
    /// Decoded width in pixels, after orientation is applied.
    pub width: u32,
    /// Decoded height in pixels, after orientation is applied.
    pub height: u32,
    /// Bits per channel in the source data (8 or 16 for the paths we support).
    pub bit_depth: u8,
    /// True when the source carries an ICC profile.
    pub has_icc: bool,
    /// Capture datetime as an RFC 3339 string. Never logged.
    pub capture_datetime: Option<String>,
    /// Exposure scale the decoder applied, recorded so WB and exposure stay
    /// correct relative to the sensor's white level (docs/03, decoder output).
    pub exposure_baseline_ev: Option<f32>,
}

impl ImageMeta {
    /// Pixel count, saturating so a corrupt header cannot overflow.
    pub fn pixel_count(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    /// True when the geometry is plausible enough to run the pipeline on.
    pub fn is_valid(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.pixel_count() <= (1u64 << 32)
            && (8..=16).contains(&self.bit_depth)
    }
}

/// Hand-written so identifying fields can never reach a log (docs/02 §4,
/// CLAUDE.md §6 rule 3). Geometry, capture conditions and flags are shown;
/// make, model and datetime are redacted.
impl std::fmt::Debug for ImageMeta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageMeta")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("bit_depth", &self.bit_depth)
            .field("orientation", &self.orientation)
            .field("source_kind", &self.source_kind)
            .field("color_space", &self.color_space)
            .field("cfa_pattern", &self.cfa_pattern)
            .field("iso", &self.iso)
            .field("exposure_time", &self.exposure_time)
            .field("f_number", &self.f_number)
            .field("focal_length", &self.focal_length)
            .field("black_level", &self.black_level)
            .field("white_level", &self.white_level)
            .field("has_icc", &self.has_icc)
            .field("exposure_baseline_ev", &self.exposure_baseline_ev)
            .field("camera_make", &redact(self.camera_make.is_some()))
            .field("camera_model", &redact(self.camera_model.is_some()))
            .field("capture_datetime", &redact(self.capture_datetime.is_some()))
            .finish()
    }
}

fn redact(present: bool) -> &'static str {
    if present { "<redacted>" } else { "<none>" }
}
