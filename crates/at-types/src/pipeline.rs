//! Pixel-affecting behavior version (docs/02 §5).
//!
//! Two builds produce byte-identical output for the same input, the same
//! `Adjustments` and the same `PIPELINE_VERSION` on the same backend, and
//! cross-backend results stay within the tolerances in docs/09 §2
//! (CLAUDE.md §6 rule 4).

/// Semver of pixel-affecting behavior.
///
/// **Bump this in the same PR as any change to any stage's math**, together
/// with regenerating the golden images and noting it in `CHANGELOG.md`
/// (CLAUDE.md §6 rule 9). A change that does not affect pixels — docs, tests,
/// refactors with proven identical output — does not bump it.
pub const PIPELINE_VERSION: &str = "0.2.0";
