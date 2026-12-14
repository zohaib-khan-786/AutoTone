//! Scene analysis and the rule-based auto algorithms (docs/04).
//!
//! Responsibilities:
//! - Global pre-pass statistics: histograms, clipping %, noise σ, blur score,
//!   key (exposure), color cast, WB estimate (docs/04 §1).
//! - Classical auto rules → a `Suggestion` (full `Adjustments` plus confidence
//!   and explanations) for exposure, WB, tone, sharpening, NR and color
//!   (docs/04 §2–8).
//!
//! The ML suggestion (Phase 3) blends with this one behind the same shape.

#![forbid(unsafe_code)]
