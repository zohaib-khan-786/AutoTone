//! Stage contracts and their test harness (docs/03 §8).
//!
//! Every stage is a pure function on one linear Rec.2020 sample. This module
//! names the stages, records what the spec promises about each one (identity,
//! monotonicity, invertibility), and provides the checks a stage must pass
//! before its pixel code is trusted. P1-2 starts here: the contracts and the
//! harness land first, the stages follow.

use crate::StageId;

/// A stage that maps one linear Rec.2020 sample to another.
pub trait Stage {
    /// Which stage this is.
    fn id(&self) -> StageId;

    /// Apply the stage to one sample. Must be finite for finite input
    /// (docs/09 §5 item 4) and must not read other pixels.
    fn apply(&self, pixel: [f32; 3]) -> [f32; 3];
}

/// A stage the spec calls invertible, with the inverse available for tests.
pub trait InvertibleStage: Stage {
    /// Undo [`Stage::apply`].
    fn apply_inverse(&self, pixel: [f32; 3]) -> [f32; 3];
}

/// What docs/03 §8 promises about one stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageContract {
    /// Stage id.
    pub id: StageId,
    /// The stage is the identity at its neutral parameters.
    pub identity_at_neutral: bool,
    /// Luminance is monotonic in its input for fixed detail.
    pub monotonic_luma: bool,
    /// The stage is invertible.
    pub invertible: bool,
}

/// The table from docs/03 §8, in pipeline order. `C4` is monotonic only for a
/// display-referred input or a disabled look curve; the harness checks the
/// display-referred case.
pub const CONTRACTS: [StageContract; 5] = [
    StageContract {
        id: StageId::B2WhiteBalance,
        identity_at_neutral: true,
        monotonic_luma: false,
        invertible: true,
    },
    StageContract {
        id: StageId::B3Exposure,
        identity_at_neutral: true,
        monotonic_luma: true,
        invertible: true,
    },
    StageContract {
        id: StageId::C1ShadowsHighlights,
        identity_at_neutral: true,
        monotonic_luma: true,
        invertible: false,
    },
    StageContract {
        id: StageId::C2BlacksWhites,
        identity_at_neutral: true,
        monotonic_luma: true,
        invertible: true,
    },
    StageContract {
        id: StageId::C3Contrast,
        identity_at_neutral: true,
        monotonic_luma: true,
        invertible: true,
    },
];

/// The contract for `id`.
pub fn contract(id: StageId) -> StageContract {
    CONTRACTS
        .iter()
        .copied()
        .find(|c| c.id == id)
        .expect("every stage id has a contract")
}

/// Relative tolerance used by the identity check: enough for one round trip
/// through f32 matrices and curve inversions.
pub const IDENTITY_TOLERANCE: f32 = 1.0e-5;

/// Rec.2020 relative luminance of a linear sample (docs/03 §9).
pub fn luma(pixel: [f32; 3]) -> f32 {
    0.2627 * pixel[0] + 0.6780 * pixel[1] + 0.0593 * pixel[2]
}

/// A deterministic sample grid: all 4×4×4 steps of `[0, 1]` plus a few
/// out-of-gamut and dark values. Small enough for a unit test, varied enough
/// to catch a curve with a hole in it.
pub fn sample_grid() -> Vec<[f32; 3]> {
    let mut out = Vec::with_capacity(4 * 4 * 4 + 4);
    for r in 0..4 {
        for g in 0..4 {
            for b in 0..4 {
                out.push([r as f32 / 3.0, g as f32 / 3.0, b as f32 / 3.0]);
            }
        }
    }
    out.push([0.001, 0.001, 0.001]);
    out.push([1.2, 0.4, 0.1]);
    out.push([0.0, 0.0, 0.0]);
    out.push([1.0, 1.0, 1.0]);
    out
}

/// Assert that `stage` is the identity at its neutral parameters.
///
/// # Panics
/// When the stage's contract does not claim an identity, or a sample moves.
pub fn check_identity<S: Stage>(stage: &S) {
    assert!(
        contract(stage.id()).identity_at_neutral,
        "{:?} has no identity contract",
        stage.id()
    );
    for pixel in sample_grid() {
        let out = stage.apply(pixel);
        for (got, want) in out.iter().zip(pixel) {
            assert!(
                (got - want).abs() <= IDENTITY_TOLERANCE,
                "{:?} is not the identity: {pixel:?} → {out:?}",
                stage.id()
            );
        }
    }
}

/// Assert that `stage` is monotonic in luminance along a neutral and a warm
/// ramp, for the samples the contract covers.
///
/// # Panics
/// When the contract does not claim monotonicity, when output is non-finite, or
/// when luminance falls while input luminance rises.
pub fn check_monotonic<S: Stage>(stage: &S) {
    assert!(
        contract(stage.id()).monotonic_luma,
        "{:?} has no monotonicity contract",
        stage.id()
    );
    for ramp in [neutral_ramp(), warm_ramp()] {
        let mut previous = f32::NEG_INFINITY;
        for pixel in ramp {
            let out = stage.apply(pixel);
            assert!(
                out.iter().all(|v| v.is_finite()),
                "{:?} produced a non-finite sample from {pixel:?}",
                stage.id()
            );
            let y = luma(out);
            assert!(
                y >= previous - 1.0e-6,
                "{:?} luminance fell from {previous} to {y} at {pixel:?}",
                stage.id()
            );
            previous = y;
        }
    }
}

/// Assert that `stage` and its inverse undo each other within `tolerance`.
///
/// # Panics
/// When the contract does not claim invertibility, or a sample does not return.
pub fn check_invertible<S: InvertibleStage>(stage: &S, tolerance: f32) {
    assert!(
        contract(stage.id()).invertible,
        "{:?} has no invertibility contract",
        stage.id()
    );
    for pixel in sample_grid() {
        let back = stage.apply_inverse(stage.apply(pixel));
        for (got, want) in back.iter().zip(pixel) {
            assert!(
                (got - want).abs() <= tolerance,
                "{:?} round trip drifted: {pixel:?} → {back:?} (tol {tolerance})",
                stage.id()
            );
        }
    }
}

fn neutral_ramp() -> Vec<[f32; 3]> {
    (0..=20)
        .map(|i| {
            let v = i as f32 / 20.0;
            [v, v, v]
        })
        .collect()
}

fn warm_ramp() -> Vec<[f32; 3]> {
    (0..=20)
        .map(|i| {
            let v = i as f32 / 20.0;
            [v, v * 0.8, v * 0.6]
        })
        .collect()
}
