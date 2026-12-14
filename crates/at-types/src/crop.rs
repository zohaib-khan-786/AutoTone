//! The crop rectangle.

use serde::{Deserialize, Serialize};

/// Crop applied to the image before geometry handling (docs/02 §4).
///
/// Coordinates are normalized to `[0, 1]` on the *source* image, so the crop is
/// resolution independent and preview matches export (CLAUDE.md §6 rule 6).
/// The full crop UI and aspect-ratio presets arrive in Phase 5.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Crop {
    /// No crop.
    #[default]
    None,
    /// Axis-aligned rectangle in normalized source coordinates.
    ///
    /// `w` and `h` are clamped to `(0, 1]` and the rectangle is clamped back
    /// inside the image by [`Crop::sanitize`].
    Rect {
        /// Left edge, `[0, 1)`.
        x: f32,
        /// Top edge, `[0, 1)`.
        y: f32,
        /// Width, `(0, 1]`.
        w: f32,
        /// Height, `(0, 1]`.
        h: f32,
    },
}

impl Crop {
    /// Force a rectangle back into a sane, finite, in-bounds shape.
    ///
    /// A degenerate or non-finite rectangle collapses to [`Crop::None`] rather
    /// than producing a zero-sized image downstream; a valid one that hangs off
    /// an edge is pulled back inside the image.
    pub fn sanitize(self) -> Self {
        match self {
            Crop::None => Crop::None,
            Crop::Rect { x, y, w, h } => {
                if ![x, y, w, h].iter().all(|v| v.is_finite()) || w <= 0.0 || h <= 0.0 {
                    return Crop::None;
                }
                let w = w.min(1.0);
                let h = h.min(1.0);
                let x = x.clamp(0.0, 1.0 - w);
                let y = y.clamp(0.0, 1.0 - h);
                Crop::Rect { x, y, w, h }
            }
        }
    }

    /// The crop as `(x, y, w, h)`, or `None` when there is no crop.
    pub fn rect(self) -> Option<(f32, f32, f32, f32)> {
        match self {
            Crop::None => None,
            Crop::Rect { x, y, w, h } => Some((x, y, w, h)),
        }
    }
}
