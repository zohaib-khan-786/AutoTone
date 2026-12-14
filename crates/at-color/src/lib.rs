//! Color science primitives (docs/02 §1, docs/03 §1).
//!
//! Responsibilities:
//! - RGB primaries + white point → RGB↔XYZ matrices, **computed** at build/test
//!   time rather than typed from memory.
//! - OKLab / OKLCH conversions (perceptual saturation and hue work).
//! - Transfer functions: sRGB and Display-P3 OETF/EOTF.
//! - Gamut mapping into the target primaries.
//! - ICC handling via `lcms2` (dependency added when the ICC path lands).
//!
//! Working space for the engine is linear Rec.2020, f32, D65.

#![forbid(unsafe_code)]
