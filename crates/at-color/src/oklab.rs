//! OKLab colour space — Björn Ottosson's matrix formulation
//! (<https://bottosson.github.io/posts/oklab/>, accessed 2026-12-14).
//!
//! The three matrices below are the constants published there, copied
//! verbatim to `f64` so the round-trip tests are not fighting float noise.
//! LMS values are `f32::cbrt`ed exactly as in the reference implementation.
//!
//! # Numerical note (docs/03 §7)
//!
//! Where an LMS component crosses zero the cube root has an infinite
//! derivative, so the `f32` quantisation of the XYZ interface (±1e-7
//! absolute) is amplified to ≈ `cbrt(1e-7)` ≈ 5e-3 in that component when
//! converting OKLab → XYZ → OKLab. The reverse direction (XYZ → OKLab →
//! XYZ, the one docs/03 §1 pins to `< 1e-5`) is unaffected: the cube
//! compresses the error straight back. In-gamut colours never hit the
//! pathology — for non-negative linear RGB every LMS component stays
//! positive (the RGB→LMS product has all-positive entries for our spaces).

use crate::matrix::Mat3;

/// `M1`: CIE XYZ (D65, scaled 0–1) → LMS.
///
/// Row-major, transcribed verbatim from Ottosson's post.
const M1: [f64; 9] = [
    0.8189330101,
    0.3618667424,
    -0.1288597137,
    0.0329845436,
    0.9293118715,
    0.0361456387,
    0.0482003018,
    0.2643662691,
    0.6338517070,
];

/// `M2`: cube-rooted LMS → OKLab.
///
/// Row-major, transcribed verbatim from Ottosson's post.
const M2: [f64; 9] = [
    0.2104542553,
    0.7936177850,
    -0.0040720468,
    1.9779984951,
    -2.4285922050,
    0.4505937099,
    0.0259040371,
    0.7827717662,
    -0.8086757660,
];

/// `M2` inverted, so `oklab_to_xyz` undoes `xyz_to_oklab` exactly (no second
/// fit of the published constants).
static M2_INVERSE: std::sync::OnceLock<Mat3> = std::sync::OnceLock::new();

/// `M1` inverted.
static M1_INVERSE: std::sync::OnceLock<Mat3> = std::sync::OnceLock::new();

fn m2_inverse() -> &'static Mat3 {
    M2_INVERSE.get_or_init(|| {
        Mat3::from_f64(M2)
            .invert()
            .expect("the published OKLab M2 matrix is invertible")
    })
}

fn m1_inverse() -> &'static Mat3 {
    M1_INVERSE.get_or_init(|| {
        Mat3::from_f64(M1)
            .invert()
            .expect("the published OKLab M1 matrix is invertible")
    })
}

/// An OKLab colour: lightness `l` in `[0, 1]` and opponent axes `a`, `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OkLab {
    /// Lightness, nominally `[0, 1]`.
    pub l: f32,
    /// Green–red axis.
    pub a: f32,
    /// Blue–yellow axis.
    pub b: f32,
}

impl OkLab {
    /// Achromatic colour at the given lightness.
    pub const fn gray(l: f32) -> Self {
        Self { l, a: 0.0, b: 0.0 }
    }

    /// `true` when every component is finite (docs/09 §5 item 4).
    pub fn is_finite(self) -> bool {
        self.l.is_finite() && self.a.is_finite() && self.b.is_finite()
    }

    /// Chroma `√(a² + b²)`.
    pub fn chroma(self) -> f32 {
        (self.a * self.a + self.b * self.b).sqrt()
    }

    /// Hue angle in degrees, `[0, 360)`. `0.0` for an achromatic colour.
    pub fn hue_degrees(self) -> f32 {
        let h = self.b.atan2(self.a).to_degrees();
        if h < 0.0 { h + 360.0 } else { h }
    }
}

/// CIE XYZ → OKLab.
pub fn xyz_to_oklab(xyz: [f32; 3]) -> OkLab {
    let lms = Mat3::from_f64(M1).apply(xyz);
    let lms_cbrt = [
        (lms[0] as f64).cbrt() as f32,
        (lms[1] as f64).cbrt() as f32,
        (lms[2] as f64).cbrt() as f32,
    ];
    let lab = Mat3::from_f64(M2).apply(lms_cbrt);
    OkLab {
        l: lab[0],
        a: lab[1],
        b: lab[2],
    }
}

/// OKLab → CIE XYZ, the exact inverse of [`xyz_to_oklab`].
pub fn oklab_to_xyz(lab: OkLab) -> [f32; 3] {
    let lms_cbrt = m2_inverse().apply([lab.l, lab.a, lab.b]);
    let lms = [
        lms_cbrt[0] * lms_cbrt[0] * lms_cbrt[0],
        lms_cbrt[1] * lms_cbrt[1] * lms_cbrt[1],
        lms_cbrt[2] * lms_cbrt[2] * lms_cbrt[2],
    ];
    m1_inverse().apply(lms)
}
