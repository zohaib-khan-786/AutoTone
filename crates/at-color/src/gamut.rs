//! Gamut mapping (docs/03 §1: "map out-of-gamut colors to the output gamut by
//! reducing OKLCH chroma at constant L and h (binary search, ≤ 12
//! iterations)"). No per-channel clipping happens here — chroma comes down
//! until the colour fits, which keeps hue and lightness intact.

use crate::oklab::{OkLab, oklab_to_xyz};
use crate::primaries::RgbPrimaries;

/// Slack, in linear-RGB units, allowed when deciding whether a colour is
/// inside the gamut. Without it the binary search drives near-white and
/// near-black chroma to zero, because `f32` rounding puts a mathematically
/// in-gamut colour a few ulps outside the box (docs/03 §7: "Document every
/// epsilon").
pub const GAMUT_EPSILON: f32 = 1.0e-3;

/// Maximum bisection steps (docs/03 §1: "≤ 12 iterations").
pub const MAX_GAMUT_ITERATIONS: u32 = 12;

/// Linear RGB of `lab` in the given primaries. `None` for singular
/// primaries, never a panic (CLAUDE.md §6 rule 7).
fn lab_to_linear_rgb(lab: OkLab, primaries: &RgbPrimaries) -> Option<[f32; 3]> {
    let to_rgb = primaries.xyz_to_rgb()?;
    Some(to_rgb.apply(oklab_to_xyz(lab)))
}

/// `true` when `lab` maps to linear RGB inside `[0, 1]` for `primaries`,
/// with [`GAMUT_EPSILON`] slack on both ends.
pub fn is_in_gamut(lab: OkLab, primaries: &RgbPrimaries) -> bool {
    if !lab.is_finite() {
        return false;
    }
    let Some(rgb) = lab_to_linear_rgb(lab, primaries) else {
        return false;
    };
    rgb.iter()
        .all(|c| c.is_finite() && (-GAMUT_EPSILON..=1.0 + GAMUT_EPSILON).contains(c))
}

/// Scale both opponent axes by `t` — constant L, constant hue.
fn scale_chroma(lab: OkLab, t: f32) -> OkLab {
    OkLab {
        l: lab.l,
        a: lab.a * t,
        b: lab.b * t,
    }
}

/// Reduce chroma at constant L and hue until `lab` fits `primaries`.
///
/// Returns the mapped colour and how many bisection steps were needed
/// (`0` when the input was already in gamut, at most
/// [`MAX_GAMUT_ITERATIONS`] otherwise). Lightness outside `[0, 1]` has no
/// in-gamut counterpart at any chroma, so it is clamped first; non-finite
/// input collapses to black rather than propagating NaN (docs/09 §5 item 4).
pub fn reduce_chroma(lab: OkLab, primaries: &RgbPrimaries) -> (OkLab, u32) {
    if !lab.is_finite() {
        return (OkLab::gray(0.0), 0);
    }
    let lab = OkLab {
        l: lab.l.clamp(0.0, 1.0),
        ..lab
    };
    if is_in_gamut(lab, primaries) {
        return (lab, 0);
    }

    // t = 0 is the neutral axis at this lightness, always inside the gamut.
    let mut lo = 0.0f32;
    let mut hi = 1.0f32;
    let mut steps = 0u32;
    while steps < MAX_GAMUT_ITERATIONS {
        let mid = (lo + hi) * 0.5;
        if is_in_gamut(scale_chroma(lab, mid), primaries) {
            lo = mid;
        } else {
            hi = mid;
        }
        steps += 1;
    }
    (scale_chroma(lab, lo), steps)
}

/// [`reduce_chroma`] without the step count, for call sites that only need
/// the mapped colour.
pub fn map_to_gamut(lab: OkLab, primaries: &RgbPrimaries) -> OkLab {
    reduce_chroma(lab, primaries).0
}
