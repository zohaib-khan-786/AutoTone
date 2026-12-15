//! `Adjustments` — the full parameter set, its ranges and its normalized form.

use serde::{Deserialize, Serialize};

use crate::params::{PARAM_ORDER, PARAM_ORDER_COUNT};

/// Inclusive numeric range, neutral point and human description of one slider.
///
/// One source of truth for every number the engine, the UI and the ML side use
/// about a parameter: CLAUDE.md §6 rule 5 forbids the UI from re-deriving any
/// of it. UIs read [`PARAM_RANGES`] (or `param_order.json`) and never hardcode
/// a min, max or default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamRange {
    /// Inclusive lower bound.
    pub min: f32,
    /// Inclusive upper bound.
    pub max: f32,
    /// The value that means "do nothing" for this parameter.
    pub neutral: f32,
    /// Display unit, e.g. `EV`, `%`, `ref-px`. Empty when dimensionless.
    pub unit: &'static str,
    /// One-line description shown in tooltips and read by assistive tech.
    pub description: &'static str,
}

impl ParamRange {
    /// Clamp `v` into range. Non-finite input collapses to `neutral` rather
    /// than propagating NaN, so an `Adjustments` is always serializable.
    pub fn clamp(self, v: f32) -> f32 {
        if !v.is_finite() {
            return self.neutral;
        }
        if v < self.min {
            self.min
        } else if v > self.max {
            self.max
        } else {
            v
        }
    }

    /// True when `v` is finite and already inside the range.
    pub fn contains(self, v: f32) -> bool {
        v.is_finite() && v >= self.min && v <= self.max
    }

    /// Map a value onto `[-1, 1]` for the ML path, **anchored at `neutral`**:
    /// `neutral` always maps to `0`, so a neutral edit is the zero vector and
    /// "no change" is a fixed point for the model. The map is monotone and
    /// bijective onto its image, so [`ParamRange::from_normalized`] inverts it.
    ///
    /// One-sided ranges (where `neutral` sits on a bound) only occupy the half
    /// of `[-1, 1]` that actually exists; `nr_luma` therefore maps to `[0, 1]`.
    pub fn to_normalized(self, v: f32) -> f32 {
        let v = self.clamp(v);
        if v >= self.neutral {
            if self.max > self.neutral {
                (v - self.neutral) / (self.max - self.neutral)
            } else {
                0.0
            }
        } else if self.neutral > self.min {
            (v - self.neutral) / (self.neutral - self.min)
        } else {
            0.0
        }
    }

    /// Inverse of [`ParamRange::to_normalized`]. Input outside `[-1, 1]` or
    /// non-finite is clamped first, so this can never produce an out-of-range
    /// or non-finite value.
    pub fn from_normalized(self, n: f32) -> f32 {
        let n = if n.is_finite() {
            n.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if n >= 0.0 {
            if self.max > self.neutral {
                self.neutral + n * (self.max - self.neutral)
            } else {
                self.neutral
            }
        } else if self.neutral > self.min {
            self.neutral + n * (self.neutral - self.min)
        } else {
            self.neutral
        }
    }
}

/// Ranges for the 17 entries of [`crate::PARAM_ORDER`], index-aligned.
///
/// `PARAM_RANGES[i]` describes `PARAM_ORDER[i]`. Do not reorder: the ML
/// contract and the sidecar format both key off these indices.
pub const PARAM_RANGES: [ParamRange; PARAM_ORDER_COUNT] = [
    ParamRange {
        min: -5.0,
        max: 5.0,
        neutral: 0.0,
        unit: "EV",
        description: "Exposure compensation in stops",
    },
    ParamRange {
        min: -100.0,
        max: 100.0,
        neutral: 0.0,
        unit: "",
        description: "White-balance temperature shift; full scale spans +/-60 mired along the Planckian locus (docs/03 B2)",
    },
    ParamRange {
        min: -100.0,
        max: 100.0,
        neutral: 0.0,
        unit: "",
        description: "White-balance tint shift; full scale spans +/-0.02 delta-uv perpendicular to the Planckian locus (docs/03 B2)",
    },
    ParamRange {
        min: -100.0,
        max: 100.0,
        neutral: 0.0,
        unit: "%",
        description: "Mid-tone contrast",
    },
    ParamRange {
        min: -100.0,
        max: 100.0,
        neutral: 0.0,
        unit: "%",
        description: "Highlight recovery or push",
    },
    ParamRange {
        min: -100.0,
        max: 100.0,
        neutral: 0.0,
        unit: "%",
        description: "Shadow lift or crush",
    },
    ParamRange {
        min: -100.0,
        max: 100.0,
        neutral: 0.0,
        unit: "%",
        description: "White point",
    },
    ParamRange {
        min: -100.0,
        max: 100.0,
        neutral: 0.0,
        unit: "%",
        description: "Black point",
    },
    ParamRange {
        min: -100.0,
        max: 100.0,
        neutral: 0.0,
        unit: "%",
        description: "Saturation of already-saturated colours, protecting skin tones",
    },
    ParamRange {
        min: -100.0,
        max: 100.0,
        neutral: 0.0,
        unit: "%",
        description: "Global saturation; C' = C * (1 + saturation/100) (docs/03 D1)",
    },
    ParamRange {
        min: -100.0,
        max: 100.0,
        neutral: 0.0,
        unit: "%",
        description: "Local mid-tone contrast (clarity)",
    },
    ParamRange {
        min: -100.0,
        max: 100.0,
        neutral: 0.0,
        unit: "%",
        description: "Atmospheric haze removal or addition",
    },
    ParamRange {
        min: 0.0,
        max: 150.0,
        neutral: 0.0,
        unit: "%",
        description: "Additional unsharp mask strength on top of the fixed internal capture-sharpening stage (docs/03 section E3); 0 adds nothing",
    },
    ParamRange {
        min: 0.3,
        max: 3.0,
        neutral: 0.8,
        unit: "ref-px",
        description: "Unsharp mask sigma in reference pixels (docs/03 section 2)",
    },
    ParamRange {
        min: 0.0,
        max: 100.0,
        neutral: 50.0,
        unit: "%",
        description: "How much fine detail the unsharp mask targets",
    },
    ParamRange {
        min: 0.0,
        max: 100.0,
        neutral: 0.0,
        unit: "%",
        description: "Luminance noise reduction",
    },
    ParamRange {
        min: 0.0,
        max: 100.0,
        neutral: 0.0,
        unit: "%",
        description: "Chroma noise reduction",
    },
];

/// Range of [`Adjustments::look_strength`] — not a `PARAM_ORDER` entry.
///
/// `[0, 1]` with the neutral point at the top, so the default is full strength
/// and the slider only ever pulls the look back toward identity.
pub const LOOK_STRENGTH_RANGE: ParamRange = ParamRange {
    min: 0.0,
    max: 1.0,
    neutral: 1.0,
    unit: "x",
    description: "Blend strength of the selected look; 0 disables it",
};

/// The complete parameter set for one edit (docs/02 §4).
///
/// The first [`PARAM_ORDER_COUNT`] fields are exactly `PARAM_ORDER`, in order;
/// `look_id` and `look_strength` follow and are deliberately outside the ML
/// contract. Crop and rotation are **not** here — they live in
/// [`crate::Geometry`], because the sidecar keeps them at the top level
/// (docs/02 §10) and the ML path does not predict them.
///
/// Every field has a range in [`PARAM_RANGES`] or [`LOOK_STRENGTH_RANGE`] —
/// the engine is the only place those numbers live (CLAUDE.md §6 rule 5).
///
/// Serde uses `deny_unknown_fields` so a sidecar written by a newer build is
/// rejected loudly instead of silently dropping an edit (docs/09 §5 item 9).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adjustments {
    // --- PARAM_ORDER[0..17] — keep in sync with params::PARAM_ORDER ---
    pub exposure_ev: f32,
    pub temperature: f32,
    pub tint: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
    pub vibrance: f32,
    pub saturation: f32,
    pub clarity: f32,
    pub dehaze: f32,
    pub sharpen_amount: f32,
    pub sharpen_radius: f32,
    pub sharpen_detail: f32,
    pub nr_luma: f32,
    pub nr_chroma: f32,
    // --- outside PARAM_ORDER ---
    pub look_id: crate::look::LookId,
    pub look_strength: f32,
    pub bit_depth: u8, // 8 or 16; controls whether F4 dither is applied
}

impl Adjustments {
    /// The neutral edit: every parameter at its neutral point, so every stage
    /// is an identity transform (docs/09 §5 item 1).
    pub fn neutral() -> Self {
        Self::default()
    }

    /// Clamp every parameter into its range, in place.
    ///
    /// Idempotent by construction: clamping an already-clamped value is a
    /// no-op, which is property 3 in docs/09 §5. Non-finite input collapses to
    /// that parameter's neutral point instead of propagating NaN.
    pub fn clamp(&mut self) {
        self.exposure_ev = PARAM_RANGES[0].clamp(self.exposure_ev);
        self.temperature = PARAM_RANGES[1].clamp(self.temperature);
        self.tint = PARAM_RANGES[2].clamp(self.tint);
        self.contrast = PARAM_RANGES[3].clamp(self.contrast);
        self.highlights = PARAM_RANGES[4].clamp(self.highlights);
        self.shadows = PARAM_RANGES[5].clamp(self.shadows);
        self.whites = PARAM_RANGES[6].clamp(self.whites);
        self.blacks = PARAM_RANGES[7].clamp(self.blacks);
        self.vibrance = PARAM_RANGES[8].clamp(self.vibrance);
        self.saturation = PARAM_RANGES[9].clamp(self.saturation);
        self.clarity = PARAM_RANGES[10].clamp(self.clarity);
        self.dehaze = PARAM_RANGES[11].clamp(self.dehaze);
        self.sharpen_amount = PARAM_RANGES[12].clamp(self.sharpen_amount);
        self.sharpen_radius = PARAM_RANGES[13].clamp(self.sharpen_radius);
        self.sharpen_detail = PARAM_RANGES[14].clamp(self.sharpen_detail);
        self.nr_luma = PARAM_RANGES[15].clamp(self.nr_luma);
        self.nr_chroma = PARAM_RANGES[16].clamp(self.nr_chroma);
        self.look_strength = LOOK_STRENGTH_RANGE.clamp(self.look_strength);
    }

    /// True when every parameter is exactly at its neutral point.
    ///
    /// Crop and rotation live in [`crate::Geometry`] and are checked there.
    pub fn is_neutral(&self) -> bool {
        PARAM_ORDER
            .iter()
            .enumerate()
            .all(|(i, name)| self.get(name).is_some_and(|v| v == PARAM_RANGES[i].neutral))
            && self.look_id == crate::look::LookId::default()
            && self.look_strength == LOOK_STRENGTH_RANGE.neutral
    }

    /// Read one of the 17 `PARAM_ORDER` parameters by name.
    ///
    /// Returns `None` for an unknown name or for a parameter outside
    /// `PARAM_ORDER`. This mapping is the single place a name becomes a field;
    /// `param_order_json_matches_struct` keeps it and `PARAM_ORDER` in step.
    pub fn get(&self, name: &str) -> Option<f32> {
        let v = match name {
            "exposure_ev" => self.exposure_ev,
            "temperature" => self.temperature,
            "tint" => self.tint,
            "contrast" => self.contrast,
            "highlights" => self.highlights,
            "shadows" => self.shadows,
            "whites" => self.whites,
            "blacks" => self.blacks,
            "vibrance" => self.vibrance,
            "saturation" => self.saturation,
            "clarity" => self.clarity,
            "dehaze" => self.dehaze,
            "sharpen_amount" => self.sharpen_amount,
            "sharpen_radius" => self.sharpen_radius,
            "sharpen_detail" => self.sharpen_detail,
            "nr_luma" => self.nr_luma,
            "nr_chroma" => self.nr_chroma,
            _ => return None,
        };
        Some(v)
    }

    /// Write one of the 17 `PARAM_ORDER` parameters by name, clamping to range.
    ///
    /// Returns `None` for an unknown name; the value is otherwise applied and
    /// clamped, so a setter can never leave the struct out of range.
    pub fn set(&mut self, name: &str, value: f32) -> Option<()> {
        let r = range_by_name(name)?;
        let v = r.clamp(value);
        match name {
            "exposure_ev" => self.exposure_ev = v,
            "temperature" => self.temperature = v,
            "tint" => self.tint = v,
            "contrast" => self.contrast = v,
            "highlights" => self.highlights = v,
            "shadows" => self.shadows = v,
            "whites" => self.whites = v,
            "blacks" => self.blacks = v,
            "vibrance" => self.vibrance = v,
            "saturation" => self.saturation = v,
            "clarity" => self.clarity = v,
            "dehaze" => self.dehaze = v,
            "sharpen_amount" => self.sharpen_amount = v,
            "sharpen_radius" => self.sharpen_radius = v,
            "sharpen_detail" => self.sharpen_detail = v,
            "nr_luma" => self.nr_luma = v,
            "nr_chroma" => self.nr_chroma = v,
            _ => return None,
        }
        Some(())
    }

    /// The range of a `PARAM_ORDER` parameter by name, or `None` if the name
    /// is not one of the 17.
    pub fn range(name: &str) -> Option<ParamRange> {
        range_by_name(name)
    }

    /// Normalize every `PARAM_ORDER` parameter to `[-1, 1]`, in `PARAM_ORDER`
    /// order (docs/02 §4). This is the vector ParamNet sees; the neutral edit
    /// maps to all zeros.
    pub fn to_normalized(&self) -> [f32; PARAM_ORDER_COUNT] {
        let mut out = [0.0; PARAM_ORDER_COUNT];
        for (i, name) in PARAM_ORDER.iter().enumerate() {
            // Every PARAM_ORDER name resolves by construction; the fallback
            // keeps this total without panicking outside tests.
            out[i] =
                PARAM_RANGES[i].to_normalized(self.get(name).unwrap_or(PARAM_RANGES[i].neutral));
        }
        out
    }

    /// Inverse of [`Adjustments::to_normalized`]: rebuild an edit from the
    /// model's output vector. Result is always in range.
    pub fn from_normalized(v: &[f32; PARAM_ORDER_COUNT]) -> Self {
        let mut a = Self::neutral();
        for (i, name) in PARAM_ORDER.iter().enumerate() {
            let value = PARAM_RANGES[i].from_normalized(v[i]);
            let _ = a.set(name, value);
        }
        a
    }
}

fn range_by_name(name: &str) -> Option<ParamRange> {
    PARAM_ORDER
        .iter()
        .position(|n| *n == name)
        .map(|i| PARAM_RANGES[i])
}

impl Default for Adjustments {
    /// Every parameter at its neutral point.
    ///
    /// `sharpen_amount` neutral is `0` because the slider is **additional**
    /// sharpening on top of the fixed internal capture-sharpening baseline
    /// stage (docs/03 §E3, decided 2026-12-14). Two things require this:
    /// docs/09 §5 item 1 says a neutral edit must equal the base render, and
    /// the unsharp mask `Y' = Y + a·(Y − G_σ(Y))` is the identity only at
    /// `a = 0`. The "capture sharpening baseline" is therefore a separate,
    /// always-on stage driven by the blur score (docs/04 §5), not the slider's
    /// default. `sharpen_radius` and `sharpen_detail` keep their documented
    /// neutrals and are inert while the amount is zero.
    fn default() -> Self {
        Self {
            exposure_ev: 0.0,
            temperature: 0.0,
            tint: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            whites: 0.0,
            blacks: 0.0,
            vibrance: 0.0,
            saturation: 0.0,
            clarity: 0.0,
            dehaze: 0.0,
            sharpen_amount: 0.0,
            sharpen_radius: 0.8,
            sharpen_detail: 50.0,
            nr_luma: 0.0,
            nr_chroma: 0.0,
            look_id: crate::look::LookId::Natural,
            look_strength: 1.0,
            bit_depth: 8,
        }
    }
}
