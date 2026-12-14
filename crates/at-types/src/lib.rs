//! Core value types shared by every crate in the workspace.
//!
//! Responsibilities (docs/02 §4):
//! - [`Adjustments`] — the full parameter set with documented ranges, neutral
//!   defaults, clamping and the normalized form used by the ML path.
//! - `PARAM_ORDER` — the single fixed parameter order shared with Python.
//! - `ImageMeta` — capture metadata (internal only, never logged).
//! - `PIPELINE_VERSION` — semver of pixel-affecting behavior.
//!
//! This crate must stay dependency-light: `serde` only (added in P0-5).

#![forbid(unsafe_code)]
