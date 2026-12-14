//! Geometry: crop and rotation.
//!
//! These are deliberately **not** part of [`crate::Adjustments`] and not part
//! of `PARAM_ORDER` — they are not continuous colour/tone scalars, the ML path
//! does not predict them, and the sidecar keeps `crop` at the top level rather
//! than inside `adjustments` (docs/02 §10).
//!
//! The edit state (docs/02 §5, `at-engine::ui_state`) carries a [`Geometry`]
//! alongside its `Adjustments`; both are clamped before they reach the engine.

use serde::{Deserialize, Serialize};

use crate::crop::Crop;

/// Range of [`Geometry::rotate`] — a geometric value, not a `PARAM_ORDER` entry.
pub const ROTATE_RANGE: crate::adjustments::ParamRange = crate::adjustments::ParamRange {
    min: -5.0,
    max: 5.0,
    neutral: 0.0,
    unit: "deg",
    description: "Straighten rotation applied after geometry handling",
};

/// Crop and rotation for one edit (docs/02 §4, §10).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geometry {
    /// Crop rectangle in normalized source coordinates, or none.
    pub crop: Crop,
    /// Straighten rotation in degrees.
    pub rotate: f32,
}

impl Geometry {
    /// No crop, no rotation.
    pub fn neutral() -> Self {
        Self::default()
    }

    /// Bring both fields back into range: the crop is sanitized and the
    /// rotation is clamped. Idempotent.
    pub fn clamp(&mut self) {
        self.crop = self.crop.sanitize();
        self.rotate = ROTATE_RANGE.clamp(self.rotate);
    }

    /// True when there is no crop and no rotation.
    pub fn is_neutral(&self) -> bool {
        self.crop == Crop::None && self.rotate == ROTATE_RANGE.neutral
    }
}

impl Default for Geometry {
    fn default() -> Self {
        Self {
            crop: Crop::None,
            rotate: 0.0,
        }
    }
}
