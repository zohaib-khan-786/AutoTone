//! CPU reference pipeline (docs/02 §1, docs/03).
//!
//! The single source of truth for pixel math in test form: every stage B1–F5
//! from docs/03 implemented on the CPU with rayon and f32. It serves as
//! - the **oracle** the GPU path is compared against (docs/09 §2), and
//! - the **fallback** when no usable GPU adapter is available.
//!
//! Rules that apply here:
//! - spatial radii are relative to image size (docs/03 §2) so preview == export;
//! - the source-kind branch (RAW vs display-referred JPEG) is handled per
//!   docs/03 §3 — never double tone-map a JPEG;
//! - each stage ships unit tests, a parity fixture where differentiable and a
//!   golden image (CLAUDE.md §6 rule 8).
//!
//! P1-2 order: [`stage`] defines the contracts and their harness first; the
//! stage implementations (B2 onwards) land after the harness is green.

#![forbid(unsafe_code)]

pub mod stage;
pub mod stages;

pub use stages::{BlacksWhites, Contrast, Exposure, WhiteBalance, chain, render};

/// Pipeline stage identifiers, named as in docs/03 §8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StageId {
    /// B2 — white balance (temperature and tint).
    B2WhiteBalance,
    /// B3 — exposure (EV).
    B3Exposure,
    /// C1 — shadows and highlights.
    C1ShadowsHighlights,
    /// C2 — blacks and whites.
    C2BlacksWhites,
    /// C3 — contrast.
    C3Contrast,
    /// C4 — base render curve + Look.
    C4Look,
    /// D1 — vibrance and saturation.
    D1VibranceSaturation,
}
