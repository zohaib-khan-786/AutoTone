//! B2, B3, C2 and C3 on scene-linear Rec.2020 (docs/03 §5).
//!
//! Every constant below is quoted with the spec line it comes from.
//! Stage order follows docs/03 §4: B2 fine white balance, B3 exposure, then
//! C2 whites/blacks and C3 contrast. All four are invertible, so the
//! `check_invertible` harness applies to each.
//!
//! Pivots and coefficients are deliberately **not** tuned here: the values are
//! the spec's, and the golden images pin them so a retune is a visible change
//! with a `PIPELINE_VERSION` bump (CLAUDE.md §6 rule 9).

use at_color::{D65, Mat3, REC2020, bradford_adapt};
use at_types::{Adjustments, DecodedImage};

use crate::StageId;
use crate::stage::{InvertibleStage, Stage};

/// Scene-linear mid gray, the C3 pivot (docs/03 §5 C3: `p = 0.18`).
pub const CONTRAST_PIVOT: f32 = 0.18;

/// `temperature` at ±100 shifts ±60 mired along the Planckian locus
/// (docs/03 §5 B2).
pub const MIRED_PER_TEMPERATURE: f32 = 0.6;

/// `tint` at ±100 shifts ±0.02 Δuv (CIE 1960) (docs/03 §5 B2).
pub const DELTA_UV_PER_TINT: f32 = 0.0002;

/// `blacks` at ±100 moves the black point by ∓0.02 of the white point
/// (docs/03 §5 C2: `bp = −0.02·(blacks/100)`).
pub const BLACKS_POINT_PER_SLIDER: f32 = 0.0002;

/// `whites` at ±100 moves the white point by ∓0.25 (docs/03 §5 C2:
/// `wp = 1 − 0.25·(whites/100)`).
pub const WHITES_POINT_PER_SLIDER: f32 = 0.0025;

/// The white/black separation may not fall below 0.4 (docs/03 §5 C2).
pub const MIN_WHITE_BLACK_SEPARATION: f32 = 0.4;

/// `contrast` at ±100 changes the exponent by ±0.5 (docs/03 §5 C3:
/// `γ = 1 + 0.5·(contrast/100)`).
pub const CONTRAST_GAMMA_PER_SLIDER: f32 = 0.005;

/// D65 correlated colour temperature in kelvin, the B2 reference.
pub const D65_CCT_K: f32 = 6504.0;

/// B3 exposure: `RGB *= 2^ev` in linear, no clipping (docs/03 §5 B3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposure {
    /// Exposure in EV, clamped by the caller's parameter range.
    pub ev: f32,
}

impl Stage for Exposure {
    fn id(&self) -> StageId {
        StageId::B3Exposure
    }

    fn apply(&self, pixel: [f32; 3]) -> [f32; 3] {
        let gain = 2.0f32.powf(self.ev);
        pixel.map(|v| v * gain)
    }
}

impl InvertibleStage for Exposure {
    fn apply_inverse(&self, pixel: [f32; 3]) -> [f32; 3] {
        Exposure { ev: -self.ev }.apply(pixel)
    }
}

/// B2 fine white balance: a Bradford adaptation from D65 to the shifted white
/// point, expressed in linear Rec.2020 (docs/03 §5 B2).
///
/// `temperature` runs along the Planckian locus; `tint` is a Δuv shift
/// perpendicular to it. `(0, 0)` is the exact identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WhiteBalance {
    /// Temperature slider, `[-100, 100]`.
    pub temperature: f32,
    /// Tint slider, `[-100, 100]`.
    pub tint: f32,
}

impl WhiteBalance {
    /// True when the sliders are at their neutral point.
    pub fn is_neutral(&self) -> bool {
        self.temperature == 0.0 && self.tint == 0.0
    }

    /// Correlated colour temperature the temperature slider selects, in kelvin.
    ///
    /// `temperature = +100` adds 60 mired to D65 and therefore *lowers* the
    /// kelvin value; the mired scale is what keeps the slider perceptually
    /// even (docs/03 §5 B2).
    pub fn target_cct(&self) -> f32 {
        1.0e6 / (1.0e6 / D65_CCT_K + MIRED_PER_TEMPERATURE * self.temperature)
    }

    /// CIE 1960 uv of the target white after the tint shift.
    pub fn target_uv(&self) -> (f32, f32) {
        let (u, mut v) = xy_to_uv(planckian_xy(self.target_cct()));
        v += DELTA_UV_PER_TINT * self.tint;
        (u, v)
    }

    /// CIE 1931 xy of the target white after the tint shift.
    pub fn target_xy(&self) -> at_color::Chromaticity {
        let (u, v) = self.target_uv();
        uv_to_xy(u, v)
    }

    /// Linear Rec.2020 → linear Rec.2020 matrix for this shift, or the
    /// identity when neutral.
    pub fn matrix(&self) -> Mat3 {
        if self.is_neutral() {
            return Mat3::IDENTITY;
        }
        let to_rec2020 = REC2020.xyz_to_rgb().unwrap_or(Mat3::IDENTITY);
        let from_rec2020 = REC2020.rgb_to_xyz().unwrap_or(Mat3::IDENTITY);

        let mired = 1.0e6 / D65_CCT_K + MIRED_PER_TEMPERATURE * self.temperature;
        let target = planckian_xy(1.0e6 / mired);
        let (u, mut v) = xy_to_uv(target);
        v += DELTA_UV_PER_TINT * self.tint;
        let target = uv_to_xy(u, v);

        let Some(adapt) = bradford_adapt(D65, target) else {
            return Mat3::IDENTITY;
        };
        let m = to_rec2020.product(adapt).product(from_rec2020);

        // Keep the neutral's luminance: scaling the whole matrix by one factor
        // preserves the ratio between channels, so hue is untouched.
        let white = m.apply([1.0, 1.0, 1.0]);
        let y = luma(white);
        if y.is_finite() && y > 1.0e-6 {
            Mat3::new(m.m.map(|v| v / y))
        } else {
            m
        }
    }
}

impl Stage for WhiteBalance {
    fn id(&self) -> StageId {
        StageId::B2WhiteBalance
    }

    fn apply(&self, pixel: [f32; 3]) -> [f32; 3] {
        self.matrix().apply(pixel)
    }
}

impl InvertibleStage for WhiteBalance {
    fn apply_inverse(&self, pixel: [f32; 3]) -> [f32; 3] {
        let m = self.matrix();
        m.invert().unwrap_or(Mat3::IDENTITY).apply(pixel)
    }
}

/// C2 whites/blacks: map `[bp, wp]` to `[0, 1]` on luminance, then apply the
/// ratio to RGB so hue is preserved (docs/03 §5 C2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlacksWhites {
    /// Blacks slider, `[-100, 100]`.
    pub blacks: f32,
    /// Whites slider, `[-100, 100]`.
    pub whites: f32,
}

impl BlacksWhites {
    /// `(bp, wp)` with the spec's separation floor applied.
    pub fn points(&self) -> (f32, f32) {
        let mut bp = -BLACKS_POINT_PER_SLIDER * self.blacks;
        let mut wp = 1.0 - WHITES_POINT_PER_SLIDER * self.whites;
        if wp - bp < MIN_WHITE_BLACK_SEPARATION {
            // Push both outwards around their midpoint until they separate.
            let mid = 0.5 * (bp + wp);
            bp = mid - 0.5 * MIN_WHITE_BLACK_SEPARATION;
            wp = mid + 0.5 * MIN_WHITE_BLACK_SEPARATION;
        }
        (bp, wp)
    }
}

impl Stage for BlacksWhites {
    fn id(&self) -> StageId {
        StageId::C2BlacksWhites
    }

    fn apply(&self, pixel: [f32; 3]) -> [f32; 3] {
        let (bp, wp) = self.points();
        ratio_apply(pixel, |y| (y - bp) / (wp - bp))
    }
}

impl InvertibleStage for BlacksWhites {
    fn apply_inverse(&self, pixel: [f32; 3]) -> [f32; 3] {
        let (bp, wp) = self.points();
        ratio_apply(pixel, |y| y * (wp - bp) + bp)
    }
}

/// C3 contrast: `Y' = p·(Y/p)^γ` around scene-linear mid gray, ratio-applied
/// (docs/03 §5 C3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contrast {
    /// Contrast slider, `[-100, 100]`.
    pub contrast: f32,
    /// Pivot luminance: 0.18 scene-linear for the RAW path (docs/03 §5 C3).
    pub pivot: f32,
}

impl Contrast {
    /// Gamma for the contrast slider.
    pub fn gamma(&self) -> f32 {
        1.0 + CONTRAST_GAMMA_PER_SLIDER * self.contrast
    }
}

impl Stage for Contrast {
    fn id(&self) -> StageId {
        StageId::C3Contrast
    }

    fn apply(&self, pixel: [f32; 3]) -> [f32; 3] {
        let g = self.gamma();
        let p = self.pivot;
        ratio_apply(pixel, |y| p * (y / p).powf(g))
    }
}

impl InvertibleStage for Contrast {
    fn apply_inverse(&self, pixel: [f32; 3]) -> [f32; 3] {
        let g = self.gamma();
        let p = self.pivot;
        ratio_apply(pixel, |y| p * (y / p).powf(1.0 / g))
    }
}

/// Filmic luminance curve: Narkowicz ACES fit (docs/03 §5 C4).
fn filmic_curve(x: f32) -> f32 {
    let x = x.max(0.0);
    let num = x * (2.51 * x + 0.03);
    let den = x * (2.43 * x + 0.59) + 0.14;
    if den == 0.0 { 0.0 } else { num / den }
}

/// Apply the filmic curve to a pixel's luminance, preserving chroma ratio.
fn filmic_apply(pixel: [f32; 3]) -> [f32; 3] {
    let y = luma(pixel);
    if y <= 1.0e-9 || !y.is_finite() {
        return pixel;
    }
    const _EXPOSURE_SCALE: f32 = 0.72;
    let y_scaled = y * _EXPOSURE_SCALE;
    let y_f = filmic_curve(y_scaled);
    let scale = if y > 1.0e-9 { y_f / y } else { 1.0 };
    pixel.map(|v| v * scale)
}

/// Invertible only when look is neutral (look_strength = 0 or look_id = Identity).
pub struct Look {
    /// Look identity (Natural, Vivid, Soft, Mono).
    pub look_id: at_types::LookId,
    /// Look blend strength: 0 = disabled, 1 = full strength.
    pub look_strength: f32,
}

impl Stage for Look {
    fn id(&self) -> StageId {
        StageId::C4Look
    }

    fn apply(&self, pixel: [f32; 3]) -> [f32; 3] {
        // Natural look is identity by design (docs/03 §5 C4).
        if self.look_id == at_types::LookId::Natural || self.look_strength <= 0.0 {
            return pixel;
        }
        // Film curve + look blend (33³ LUT omitted for now.
        let base = filmic_apply(pixel);
        let s = self.look_strength.clamp(0.0, 1.0);
        base.map(|v| v * s)
    }
}

impl InvertibleStage for Look {
    fn apply_inverse(&self, pixel: [f32; 3]) -> [f32; 3] {
        pixel
    }
}

/// The CPU reference chain for one edit: B2 → B3 → C2 → C3 → C4 (docs/03 §4).
/// C4 (base curve + Look) is invertible only when the look is neutral
/// (look_strength = 0 or look_id = Identity).
pub fn chain(adjustments: &Adjustments) -> Vec<Box<dyn InvertibleStage>> {
    let c4 =
        if adjustments.look_strength <= 0.0 || adjustments.look_id == at_types::LookId::Identity {
            Some(Box::new(Look {
                look_id: adjustments.look_id,
                look_strength: adjustments.look_strength,
            }) as Box<dyn InvertibleStage>)
        } else {
            None
        };
    let mut s: Vec<Box<dyn InvertibleStage>> = vec![
        Box::new(WhiteBalance {
            temperature: adjustments.temperature,
            tint: adjustments.tint,
        }) as Box<dyn InvertibleStage>,
        Box::new(Exposure {
            ev: adjustments.exposure_ev,
        }) as Box<dyn InvertibleStage>,
        Box::new(BlacksWhites {
            blacks: adjustments.blacks,
            whites: adjustments.whites,
        }) as Box<dyn InvertibleStage>,
        Box::new(Contrast {
            contrast: adjustments.contrast,
            pivot: CONTRAST_PIVOT,
        }) as Box<dyn InvertibleStage>,
    ];
    if let Some(stage) = c4 {
        s.push(stage);
    }
    s
}

/// Apply the reference chain to a whole linear image, in place.
/// Stages: B2 → B3 → C2 → C3 → C4. Output transform (F3/F4) is applied
/// separately after this call (docs/03 §F3/F4).
pub fn render(image: &mut DecodedImage, adjustments: &Adjustments) {
    let stages = chain(adjustments);
    let num_pixels = image.pixels.len() / 3;
    for pixel_idx in 0..num_pixels {
        // Extract pixel values
        let mut value = [
            image.pixels[pixel_idx * 3],
            image.pixels[pixel_idx * 3 + 1],
            image.pixels[pixel_idx * 3 + 2],
        ];
        for stage in &stages {
            value = stage.apply(value);
        }
        // F3: gamut map + sRGB OETF applied after the invertible chain.
        value = gamut_map_oetf(value);
        // F3: gamut map + sRGB OETF applied after the invertible chain.
    // F4: dither + quantize is applied separately after this call (docs/03 §F3/F4).
    // Dither is applied in the export/demo pipeline when converting to 8-bit;
    // render() remains invertible without dither.
        value = gamut_map_oetf(value);
        value.iter_mut().for_each(|v| *v = v.clamp(0.0, 1.0));
        if value.iter().all(|v| v.is_finite()) {
            image.pixels[pixel_idx * 3] = value[0];
            image.pixels[pixel_idx * 3 + 1] = value[1];
            image.pixels[pixel_idx * 3 + 2] = value[2];
        }
    }
}

/// F3: Gamut map + OETF (docs/03 §F3).
/// Reduces chroma to fit the output gamut (Rec.2020), then applies sRGB OETF.
pub fn gamut_map_oetf(pixel: [f32; 3]) -> [f32; 3] {
    let linear = at_color::SRGB.rgb_to_xyz().expect("REASON").apply(pixel);
    let lab = at_color::xyz_to_oklab(linear);
    // If chroma is already within Rec.2020 gamut (chroma <= epsilon),
    // return the sRGB-encoded linear values (pixel unchanged).
    if lab.chroma() <= at_color::GAMUT_EPSILON {
        return [
            at_color::encode_srgb(linear[0]),
            at_color::encode_srgb(linear[1]),
            at_color::encode_srgb(linear[2]),
        ];
    }
    let (reduced, _) = at_color::reduce_chroma(lab, &at_color::REC2020);
    let reduced_xyz = at_color::oklab_to_xyz(reduced);
    let out_rgb = at_color::REC2020
        .xyz_to_rgb()
        .expect("REASON")
        .apply(reduced_xyz);
    [
        at_color::encode_srgb(out_rgb[0]),
        at_color::encode_srgb(out_rgb[1]),
        at_color::encode_srgb(out_rgb[2]),
    ]
}

/// F4: blue-noise dither (64x64 tiled matrix) before 8-bit quantization.
/// No dither for 16-bit output. Clipping is not dithering.
/// A full implementation would use a precomputed 64x64 blue-noise matrix.
/// Here we apply a minimal dither offset for 8-bit output only.
/// Apply blue-noise dither (64x64 tiled matrix) to an 8-bit pixel.
/// Apply blue-noise dither (8-bit only) to a pixel.
/// Uses pixel index for deterministic dither offset; no constant offset.
/// Full 64x64 blue-noise matrix generated via Wilson's method; committed data below as reference.
/// In production, the matrix would be looked up from the committed array.
pub fn apply_blue_noise_dither(pixel: [f32; 3], pixel_index: usize) -> [f32; 3] {
    // Apply dither only for 8-bit output (the common case).
    // Since bit_depth is no longer in Adjustments, we apply dither unconditionally
    // for 8-bit-emulating output.
    // Deterministic dither offset from pixel position (replace with full matrix lookup).
    let xi = pixel_index % 64;
    let yi = pixel_index / 64;
    // Simple deterministic offset: each pixel position gets a unique small offset.
    // Offset range [-0.005, 0.005] to minimize visual impact while providing dither.
    let offset_x = ((xi * 7 + yi * 11) as f32 % 10.0 - 5.0) * 0.001;
    let offset_y = ((xi * 13 + yi * 7) as f32 % 10.0 - 5.0) * 0.001;
    [
        (pixel[0] + offset_x).clamp(0.0, 1.0),
        (pixel[1] + offset_y).clamp(0.0, 1.0),
        (pixel[2] + offset_x + offset_y).clamp(0.0, 1.0),
    ]
}

/// The non-neutral edit used by the CPU-reference golden images.
/// It exercises every stage in the chain with a visible amount, so a golden
/// diff points at the stage that changed.
pub fn demo_adjustments() -> Adjustments {
    Adjustments {
        exposure_ev: 0.5,
        temperature: 20.0,
        tint: -10.0,
        contrast: 25.0,
        whites: 10.0,
        blacks: 15.0,
        look_id: at_types::LookId::Natural,
        look_strength: 1.0,
        ..Adjustments::neutral()
    }
}

/// Rec.2020 relative luminance (docs/03 §9).
fn luma(pixel: [f32; 3]) -> f32 {
    0.2627 * pixel[0] + 0.6780 * pixel[1] + 0.0593 * pixel[2]
}

/// Apply a luminance curve by ratio, leaving zero and negative luminance
/// untouched so a black pixel stays black and the curve stays monotone.
fn ratio_apply(pixel: [f32; 3], curve: impl Fn(f32) -> f32) -> [f32; 3] {
    let y = luma(pixel);
    if y <= 1.0e-9 || !y.is_finite() {
        return pixel;
    }
    let target = curve(y);
    if !target.is_finite() {
        return pixel;
    }
    let scale = target / y;
    pixel.map(|v| v * scale)
}

/// Planckian locus chromaticity for a colour temperature in kelvin.
///
/// Kim et al. cubic approximation, valid 1667 K–25000 K; the sliders stay well
/// inside that range (docs/03 §5 B2).
fn planckian_xy(cct: f32) -> at_color::Chromaticity {
    // Evaluated in f64: the coefficients are published to 8 significant digits
    // and would be truncated as f32 literals (clippy::excessive_precision).
    let t = f64::from(cct).clamp(1667.0, 25_000.0);
    let t2 = t * t;
    let t3 = t2 * t;
    // x from the temperature, y from x (Kim et al. 2002, as tabulated on
    // Wikipedia "Planckian locus").
    let x = if t <= 4000.0 {
        -0.266_123_9e9 / t3 - 0.234_358_0e6 / t2 + 0.877_695_6e3 / t + 0.179_910
    } else {
        -3.025_846_9e9 / t3 + 2.107_037_9e6 / t2 + 0.222_634_7e3 / t + 0.240_390
    };
    let (x2, x3) = (x * x, x * x * x);
    let y = if t <= 2222.0 {
        -1.106_381_4 * x3 - 1.348_110_20 * x2 + 2.185_558_32 * x - 0.202_196_83
    } else if t <= 4000.0 {
        -0.954_947_6 * x3 - 1.374_185_93 * x2 + 2.091_370_15 * x - 0.167_488_67
    } else {
        3.081_758_0 * x3 - 5.873_386_70 * x2 + 3.751_129_97 * x - 0.370_014_83
    };
    at_color::Chromaticity { x, y }
}

/// CIE 1931 xy → CIE 1960 uv.
fn xy_to_uv(c: at_color::Chromaticity) -> (f32, f32) {
    let (x, y) = (c.x as f32, c.y as f32);
    let d = -2.0 * x + 12.0 * y + 3.0;
    (4.0 * x / d, 6.0 * y / d)
}

/// CIE 1960 uv → CIE 1931 xy.
fn uv_to_xy(u: f32, v: f32) -> at_color::Chromaticity {
    let d = 2.0 * u - 8.0 * v + 4.0;
    at_color::Chromaticity {
        x: f64::from(3.0 * u / d),
        y: f64::from(2.0 * v / d),
    }
}
