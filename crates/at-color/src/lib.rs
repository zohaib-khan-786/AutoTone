//! Color science primitives (docs/02 §1, docs/03 §1).
//!
//! Responsibilities:
//! - RGB primaries + white point → RGB↔XYZ matrices, **computed** from
//!   chromaticities rather than typed from memory.
//! - OKLab / OKLCH conversions (perceptual saturation and hue work).
//! - Transfer functions: sRGB and Display-P3 OETF/EOTF (Display P3 reuses the
//!   sRGB transfer function on wider primaries, docs/03 §1).
//! - Gamut mapping into the target primaries by chroma reduction.
//! - ICC handling: `at-io` parses matrix/TRC profiles and uses
//!   [`bradford_adapt`] to move the D50 profile connection space to D65.
//!
//! Working space for the engine is linear Rec.2020, f32, D65.

#![forbid(unsafe_code)]

pub mod gamut;
pub mod matrix;
pub mod oklab;
pub mod primaries;
pub mod transfer;

pub use gamut::{GAMUT_EPSILON, MAX_GAMUT_ITERATIONS, is_in_gamut, map_to_gamut, reduce_chroma};
pub use matrix::Mat3;
pub use oklab::{OkLab, oklab_to_xyz, xyz_to_oklab};
pub use primaries::{
    ADOBE_RGB, Chromaticity, D50, D65, DISPLAY_P3, REC2020, RgbPrimaries, SRGB, bradford_adapt,
};
pub use transfer::{decode_srgb, encode_srgb};

/// OKLCH: `C = sqrt(a² + b²)`, `h = atan2(b, a)` (docs/03 §1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OkLch {
    /// Lightness, nominally `[0, 1]`.
    pub l: f32,
    /// Chroma, `≥ 0`.
    pub c: f32,
    /// Hue angle in degrees, `[0, 360)`.
    pub h: f32,
}

impl OkLch {
    /// Split an OKLab colour into polar form.
    pub fn from_lab(lab: OkLab) -> Self {
        Self {
            l: lab.l,
            c: lab.chroma(),
            h: lab.hue_degrees(),
        }
    }

    /// Back to rectangular OKLab. `h` outside `[0, 360)` is normalised first,
    /// so any hue angle round-trips to the same colour.
    pub fn to_lab(self) -> OkLab {
        let h = self.h.to_radians();
        OkLab {
            l: self.l,
            a: self.c * h.cos(),
            b: self.c * h.sin(),
        }
    }
}
