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

/// The CPU reference chain for one edit: B2 → B3 → C2 → C3 (docs/03 §4).
///
/// Later stages (C1, C4, D1, E1, E3) are not implemented yet; the chain is the
/// prefix that is, and it is what the goldens cover.
pub fn chain(adjustments: &Adjustments) -> Vec<Box<dyn InvertibleStage>> {
    vec![
        Box::new(WhiteBalance {
            temperature: adjustments.temperature,
            tint: adjustments.tint,
        }),
        Box::new(Exposure {
            ev: adjustments.exposure_ev,
        }),
        Box::new(BlacksWhites {
            blacks: adjustments.blacks,
            whites: adjustments.whites,
        }),
        Box::new(Contrast {
            contrast: adjustments.contrast,
            pivot: CONTRAST_PIVOT,
        }),
    ]
}

/// Apply the reference chain to a whole linear image, in place.
pub fn render(image: &mut DecodedImage, adjustments: &Adjustments) {
    let stages = chain(adjustments);
    for pixel in image.pixels.as_chunks_mut::<3>().0 {
        let mut value = [pixel[0], pixel[1], pixel[2]];
        for stage in &stages {
            value = stage.apply(value);
        }
        if value.iter().all(|v| v.is_finite()) {
            pixel.copy_from_slice(&value);
        }
    }
}

/// The non-neutral edit used by the CPU-reference golden images.
///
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
