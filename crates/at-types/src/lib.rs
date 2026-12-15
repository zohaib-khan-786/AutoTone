//! Core value types shared by every crate in the workspace.
//!
//! Responsibilities (docs/02 §4):
//! - [`Adjustments`] — the full parameter set with documented ranges, neutral
//!   defaults, clamping and the normalized form used by the ML path.
//! - [`Geometry`] — crop and rotation, kept separate from `Adjustments`
//!   because they are geometric, not ML parameters (docs/02 §10).
//! - [`PARAM_ORDER`] — the single fixed parameter order shared with Python,
//!   exported as JSON by [`param_order_json`] (regenerate with `just gen-params`).
//! - [`ImageMeta`] — capture metadata (internal only, never logged).
//! - [`PIPELINE_VERSION`] — semver of pixel-affecting behavior.
//!
//! This crate is the root of the dependency graph (docs/02 §1) and must stay
//! dependency-light: `serde` and `serde_json` only.

#![forbid(unsafe_code)]

mod adjustments;
mod crop;
mod geometry;
mod image;
mod look;
mod meta;
mod params;
mod pipeline;

pub use adjustments::{Adjustments, LOOK_STRENGTH_RANGE, PARAM_RANGES, ParamRange};
pub use crop::Crop;
pub use geometry::{Geometry, ROTATE_RANGE};
pub use image::DecodedImage;
pub use look::LookId;
pub use meta::{CfaPattern, ColorSpace, ImageMeta, Orientation, SourceKind};
pub use params::{
    ML_OUTPUT_PARAM_INDICES, ML_OUTPUT_PARAMS, PARAM_ORDER, PARAM_ORDER_COUNT,
    PARAM_ORDER_JSON_PATH, param_order_json,
};
pub use pipeline::PIPELINE_VERSION;
