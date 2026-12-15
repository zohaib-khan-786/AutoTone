//! Small ICC reader for matrix/TRC display profiles (docs/03 §3.2).
//!
//! Most camera and display profiles are a 3×3 matrix plus one tone curve per
//! channel. We support exactly that shape: `rXYZ`/`gXYZ`/`bXYZ` + `rTRC`/
//! `gTRC`/`bTRC` (curv or para). LUT-based profiles (`A2B0`, CMYK, …) are
//! rejected with a typed error rather than decoded with a wrong assumption.
//!
//! The profile connection space is XYZ **D50**; the engine works in linear
//! Rec.2020 **D65**, so every conversion goes through Bradford adaptation.

use at_color::{
    ADOBE_RGB, D50, D65, DISPLAY_P3, Mat3, RgbPrimaries, SRGB, bradford_adapt, decode_srgb,
    encode_srgb,
};
use at_types::ColorSpace;

use crate::error::IoError;

/// A tone curve from a `curv` or `para` tag.
#[derive(Clone, Debug, PartialEq)]
enum Trc {
    /// `x^gamma`.
    Gamma(f32),
    /// Sampled curve, `[0, 1]` output for uniform input.
    Table(Vec<f32>),
    /// `para` function type 0..=4 with its parameters in profile order.
    Parametric { kind: u16, params: [f32; 7] },
}

impl Trc {
    /// Linear value from an encoded sample in `[0, 1]`.
    fn decode(&self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        match self {
            Self::Gamma(g) => x.powf(*g),
            Self::Table(table) => {
                if table.is_empty() {
                    return x;
                }
                let pos = x * (table.len() - 1) as f32;
                let lo = pos.floor() as usize;
                let hi = (lo + 1).min(table.len() - 1);
                let t = pos - lo as f32;
                table[lo] * (1.0 - t) + table[hi] * t
            }
            Self::Parametric { kind, params } => {
                let [g, a, b, c, d, e, f] = *params;
                match kind {
                    0 => x.powf(g),
                    1 => (a * x + b).max(0.0).powf(g),
                    2 => (a * x + b).max(0.0).powf(g) + c,
                    3 => {
                        if x >= d {
                            (a * x + b).max(0.0).powf(g)
                        } else {
                            c * x
                        }
                    }
                    _ => {
                        if x >= d {
                            (a * x + b).max(0.0).powf(g) + e
                        } else {
                            c * x + f
                        }
                    }
                }
            }
        }
    }

    /// Inverse of [`Self::decode`], by bisection (all supported curves are
    /// monotonic on `[0, 1]`).
    fn encode(&self, y: f32) -> f32 {
        let y = y.clamp(0.0, 1.0);
        // Bisection on the monotonic curve; the cost is irrelevant next to a
        // JPEG decode, and it works for gamma, table and parametric alike.
        let mut lo = 0.0f32;
        let mut hi = 1.0f32;
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if self.decode(mid) < y {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    }
}

/// A parsed matrix/TRC ICC profile.
#[derive(Clone, Debug, PartialEq)]
pub struct IccProfile {
    /// The original profile bytes, copied verbatim to an export.
    pub raw: Vec<u8>,
    /// `desc` tag text when present, for messages and tests.
    pub description: Option<String>,
    /// The RGB space we recognised, or `Unknown`.
    pub space: ColorSpace,
    /// Profile RGB → XYZ D50.
    matrix: Mat3,
    trc: [Trc; 3],
    /// Profile RGB → linear Rec.2020 D65.
    to_working: Mat3,
    /// Linear Rec.2020 D65 → profile RGB (the inverse matrix).
    from_working: Mat3,
}

impl IccProfile {
    /// Parse a profile. Returns [`IoError::Unsupported`] for shapes we do not
    /// handle (LUT-based profiles, missing tags, truncated data).
    pub fn parse(bytes: &[u8]) -> Result<Self, IoError> {
        if bytes.len() < 132 {
            return Err(IoError::Unsupported("ICC profile is too short".to_owned()));
        }
        let declared = read_u32(bytes, 0)? as usize;
        if declared > bytes.len() {
            return Err(IoError::Unsupported(format!(
                "ICC profile claims {declared} bytes, file has {}",
                bytes.len()
            )));
        }
        let color_space = &bytes[16..20];
        if color_space != b"RGB " {
            return Err(IoError::Unsupported(format!(
                "ICC profile colour space `{}` is not RGB",
                String::from_utf8_lossy(color_space)
            )));
        }
        let tag_count = read_u32(bytes, 128)? as usize;
        let mut tags = Vec::with_capacity(tag_count);
        for i in 0..tag_count {
            let base = 132 + i * 12;
            let sig = read_bytes(bytes, base, 4)?;
            let offset = read_u32(bytes, base + 4)? as usize;
            let size = read_u32(bytes, base + 8)? as usize;
            if offset + size > bytes.len() {
                return Err(IoError::Unsupported(
                    "ICC tag outside the profile".to_owned(),
                ));
            }
            tags.push((sig, &bytes[offset..offset + size]));
        }
        let find = |name: &[u8; 4]| {
            tags.iter()
                .find(|(sig, _)| *sig == name)
                .map(|(_, data)| *data)
        };

        let mut matrix = [0.0f32; 9];
        for (i, name) in [b"rXYZ", b"gXYZ", b"bXYZ"].iter().enumerate() {
            let data = find(name)
                .ok_or_else(|| IoError::Unsupported("ICC profile has no matrix tags".to_owned()))?;
            let column = parse_xyz(data)?;
            matrix[i] = column[0];
            matrix[3 + i] = column[1];
            matrix[6 + i] = column[2];
        }
        let matrix = Mat3::new(matrix);

        let mut trc: [Trc; 3] = [Trc::Gamma(1.0), Trc::Gamma(1.0), Trc::Gamma(1.0)];
        for (i, name) in [b"rTRC", b"gTRC", b"bTRC"].iter().enumerate() {
            let data = find(name)
                .ok_or_else(|| IoError::Unsupported("ICC profile has no TRC tags".to_owned()))?;
            trc[i] = parse_trc(data)?;
        }

        let to_d65 = bradford_adapt(D50, D65)
            .ok_or_else(|| IoError::Unsupported("Bradford adaptation failed".to_owned()))?;
        let to_d50 = bradford_adapt(D65, D50)
            .ok_or_else(|| IoError::Unsupported("Bradford adaptation failed".to_owned()))?;
        let from_working = matrix
            .invert()
            .ok_or_else(|| IoError::Unsupported("ICC matrix is singular".to_owned()))?;

        let rec2020_to_xyz = at_color::REC2020
            .rgb_to_xyz()
            .ok_or_else(|| IoError::Unsupported("Rec.2020 matrix failed".to_owned()))?;
        let xyz_to_rec2020 = at_color::REC2020
            .xyz_to_rgb()
            .ok_or_else(|| IoError::Unsupported("Rec.2020 matrix failed".to_owned()))?;

        Ok(Self {
            raw: bytes[..declared].to_vec(),
            description: find(b"desc").and_then(parse_desc),
            space: classify(matrix),
            matrix,
            trc,
            to_working: xyz_to_rec2020.product(to_d65).product(matrix),
            from_working: from_working.product(to_d50).product(rec2020_to_xyz),
        })
    }

    /// Encoded profile RGB → linear Rec.2020 D65.
    pub fn to_linear(&self, encoded: [f32; 3]) -> [f32; 3] {
        let linear = [
            self.trc[0].decode(encoded[0]),
            self.trc[1].decode(encoded[1]),
            self.trc[2].decode(encoded[2]),
        ];
        self.to_working.apply(linear)
    }

    /// Linear Rec.2020 D65 → encoded profile RGB, clamped to the profile gamut.
    pub fn from_linear(&self, linear: [f32; 3]) -> [f32; 3] {
        let rgb = self.from_working.apply(linear);
        [
            self.trc[0].encode(rgb[0]),
            self.trc[1].encode(rgb[1]),
            self.trc[2].encode(rgb[2]),
        ]
    }

    /// Profile RGB → XYZ D50 (for tests and diagnostics).
    pub fn to_xyz_d50(&self, encoded: [f32; 3]) -> [f32; 3] {
        let linear = [
            self.trc[0].decode(encoded[0]),
            self.trc[1].decode(encoded[1]),
            self.trc[2].decode(encoded[2]),
        ];
        self.matrix.apply(linear)
    }
}

/// Fallback conversion when no profile is embedded: sRGB.
pub fn srgb_to_linear(encoded: [f32; 3]) -> [f32; 3] {
    let to_xyz = SRGB.rgb_to_xyz().unwrap_or(Mat3::IDENTITY);
    let xyz = to_xyz.apply([
        decode_srgb(encoded[0]),
        decode_srgb(encoded[1]),
        decode_srgb(encoded[2]),
    ]);
    at_color::REC2020
        .xyz_to_rgb()
        .unwrap_or(Mat3::IDENTITY)
        .apply(xyz)
}

/// Inverse of [`srgb_to_linear`].
pub fn linear_to_srgb(linear: [f32; 3]) -> [f32; 3] {
    let xyz = at_color::REC2020
        .rgb_to_xyz()
        .unwrap_or(Mat3::IDENTITY)
        .apply(linear);
    let rgb = SRGB.xyz_to_rgb().unwrap_or(Mat3::IDENTITY).apply(xyz);
    [
        encode_srgb(rgb[0]),
        encode_srgb(rgb[1]),
        encode_srgb(rgb[2]),
    ]
}

/// Assemble a JPEG APP2 ICC profile from its chunks (sequence order).
pub fn icc_from_app2(payloads: &[Vec<u8>]) -> Result<Option<Vec<u8>>, IoError> {
    const MARKER: &[u8; 12] = b"ICC_PROFILE\0";
    let mut chunks: Vec<(u8, u8, &[u8])> = Vec::new();
    for payload in payloads {
        if payload.len() < 14 || &payload[..12] != MARKER {
            continue;
        }
        chunks.push((payload[12], payload[13], &payload[14..]));
    }
    if chunks.is_empty() {
        return Ok(None);
    }
    chunks.sort_by_key(|(seq, _, _)| *seq);
    let total = chunks[0].1;
    if chunks.len() != usize::from(total) {
        return Err(IoError::Unsupported(format!(
            "ICC profile has {} of {total} chunks",
            chunks.len()
        )));
    }
    let mut out = Vec::new();
    for (_, _, data) in chunks {
        out.extend_from_slice(data);
    }
    Ok(Some(out))
}

/// PNG `iCCP`: profile name, NUL, compression method, zlib-compressed profile.
pub fn icc_from_png_iccp(chunk: &[u8]) -> Result<Vec<u8>, IoError> {
    let Some(nul) = chunk.iter().position(|&b| b == 0) else {
        return Err(IoError::Corrupt("PNG iCCP has no profile name".to_owned()));
    };
    if chunk.len() < nul + 2 {
        return Err(IoError::Corrupt("PNG iCCP is truncated".to_owned()));
    }
    if chunk[nul + 1] != 0 {
        return Err(IoError::Unsupported(
            "PNG iCCP compression method is not 0".to_owned(),
        ));
    }
    miniz_oxide::inflate::decompress_to_vec_zlib(&chunk[nul + 2..])
        .map_err(|_| IoError::Corrupt("PNG iCCP zlib stream is invalid".to_owned()))
}

/// Build a PNG `iCCP` chunk body from a raw profile.
pub fn icc_to_png_iccp(profile: &[u8]) -> Vec<u8> {
    let mut out = b"Autotone ICC\0".to_vec();
    out.push(0); // compression method: zlib
    out.extend_from_slice(&miniz_oxide::deflate::compress_to_vec_zlib(profile, 9));
    out
}

fn read_bytes(bytes: &[u8], at: usize, len: usize) -> Result<&[u8], IoError> {
    bytes
        .get(at..at + len)
        .ok_or_else(|| IoError::Unsupported("ICC profile is truncated".to_owned()))
}

fn read_u32(bytes: &[u8], at: usize) -> Result<u32, IoError> {
    let b = read_bytes(bytes, at, 4)?;
    Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_s15f16(bytes: &[u8], at: usize) -> Result<f32, IoError> {
    let b = read_bytes(bytes, at, 4)?;
    Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f32 / 65536.0)
}

fn parse_xyz(data: &[u8]) -> Result<[f32; 3], IoError> {
    if data.len() < 20 || &data[..4] != b"XYZ " {
        return Err(IoError::Unsupported(
            "ICC matrix tag is not an XYZ type".to_owned(),
        ));
    }
    Ok([
        read_s15f16(data, 8)?,
        read_s15f16(data, 12)?,
        read_s15f16(data, 16)?,
    ])
}

fn parse_trc(data: &[u8]) -> Result<Trc, IoError> {
    match data.get(..4) {
        Some(b"curv") => {
            let count = read_u32(data, 8)? as usize;
            match count {
                0 => Ok(Trc::Gamma(1.0)),
                1 => {
                    let gamma = read_bytes(data, 12, 2)?;
                    Ok(Trc::Gamma(
                        f32::from(u16::from_be_bytes([gamma[0], gamma[1]])) / 256.0,
                    ))
                }
                n => {
                    if data.len() < 12 + n * 2 {
                        return Err(IoError::Unsupported(
                            "ICC curv table is truncated".to_owned(),
                        ));
                    }
                    let mut table = Vec::with_capacity(n);
                    for i in 0..n {
                        let v = read_bytes(data, 12 + i * 2, 2)?;
                        table.push(f32::from(u16::from_be_bytes([v[0], v[1]])) / 65535.0);
                    }
                    Ok(Trc::Table(table))
                }
            }
        }
        Some(b"para") => {
            let kind = read_bytes(data, 8, 2)?;
            let kind = u16::from_be_bytes([kind[0], kind[1]]);
            let count = match kind {
                0 => 1,
                1 => 3,
                2 => 4,
                3 => 5,
                4 => 7,
                other => {
                    return Err(IoError::Unsupported(format!(
                        "ICC parametric curve type {other}"
                    )));
                }
            };
            let mut params = [0.0f32; 7];
            // `para`: 4-byte signature, 4 reserved, 2-byte function type, then
            // s15Fixed16 params.
            for (i, slot) in params.iter_mut().enumerate().take(count) {
                *slot = read_s15f16(data, 10 + i * 4)?;
            }
            // Fill the unused slots with identity defaults so decode is total.
            if kind == 1 {
                params[3] = params[1];
                params[4] = params[2];
            }
            Ok(Trc::Parametric { kind, params })
        }
        _ => Err(IoError::Unsupported(
            "ICC tone curve is not curv or para".to_owned(),
        )),
    }
}

fn parse_desc(data: &[u8]) -> Option<String> {
    if &data[..4] != b"desc" {
        return None;
    }
    let len = read_u32(data, 8).ok()? as usize;
    let text = data.get(12..12 + len)?;
    let text = text.split(|&b| b == 0).next().unwrap_or(text);
    let text = String::from_utf8_lossy(text).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// Name a profile by comparing its D50 matrix to the spaces we know.
fn classify(matrix: Mat3) -> ColorSpace {
    let known: [(RgbPrimaries, ColorSpace); 3] = [
        (SRGB, ColorSpace::Srgb),
        (DISPLAY_P3, ColorSpace::DisplayP3),
        (ADOBE_RGB, ColorSpace::AdobeRgb),
    ];
    let to_d50 = bradford_adapt(D65, D50);
    for (primaries, space) in known {
        let Some(rgb_to_xyz) = primaries.rgb_to_xyz() else {
            continue;
        };
        let Some(adapted) = to_d50.map(|m| m.product(rgb_to_xyz)) else {
            continue;
        };
        let mut close = true;
        for i in 0..9 {
            if (matrix.m[i] - adapted.m[i]).abs() > 2.0e-3 {
                close = false;
                break;
            }
        }
        if close {
            return space;
        }
    }
    ColorSpace::Unknown
}
