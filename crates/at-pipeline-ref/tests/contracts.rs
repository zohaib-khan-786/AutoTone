//! P1-2 scaffolding: the docs/03 §8 contracts and their harness.
//!
//! These tests pin the harness itself with small stand-in stages, so a stage
//! implementation added later can be checked by calling `check_identity`,
//! `check_monotonic` or `check_invertible` and nothing else. A stand-in stage is
//! *not* a pipeline stage: it exists only to prove the checks can fail.

use at_pipeline_ref::StageId;
use at_pipeline_ref::stage::{
    CONTRACTS, IDENTITY_TOLERANCE, InvertibleStage, Stage, check_identity, check_invertible,
    check_monotonic, contract, luma, sample_grid,
};

/// The identity, for any stage id.
struct Identity(StageId);

impl Stage for Identity {
    fn id(&self) -> StageId {
        self.0
    }
    fn apply(&self, pixel: [f32; 3]) -> [f32; 3] {
        pixel
    }
}

/// A monotone exposure-like gain, invertible.
const GAIN: f32 = 0.8;

struct Gain(StageId);

impl Stage for Gain {
    fn id(&self) -> StageId {
        self.0
    }
    fn apply(&self, pixel: [f32; 3]) -> [f32; 3] {
        pixel.map(|v| v * GAIN)
    }
}

impl InvertibleStage for Gain {
    fn apply_inverse(&self, pixel: [f32; 3]) -> [f32; 3] {
        pixel.map(|v| v / GAIN)
    }
}

/// A stage that shifts every sample: the identity check must catch it.
struct Shifted;

impl Stage for Shifted {
    fn id(&self) -> StageId {
        StageId::B2WhiteBalance
    }
    fn apply(&self, pixel: [f32; 3]) -> [f32; 3] {
        [pixel[0] + 0.01, pixel[1] + 0.01, pixel[2] + 0.01]
    }
}

/// A non-monotone stage: it folds the top of the ramp down.
struct Folded;

impl Stage for Folded {
    fn id(&self) -> StageId {
        StageId::C3Contrast
    }
    fn apply(&self, pixel: [f32; 3]) -> [f32; 3] {
        pixel.map(|v| if v > 0.75 { 0.5 } else { v })
    }
}

#[test]
fn contracts_match_the_spec_table() {
    // docs/03 §8: B2 (no monotonic, invertible), B3 (monotonic, invertible),
    // C1 (monotonic, not invertible), C2 and C3 (monotonic, invertible).
    let expected = [
        (StageId::B2WhiteBalance, false, true),
        (StageId::B3Exposure, true, true),
        (StageId::C1ShadowsHighlights, true, false),
        (StageId::C2BlacksWhites, true, true),
        (StageId::C3Contrast, true, true),
    ];
    assert_eq!(CONTRACTS.len(), expected.len());
    for (id, monotonic, invertible) in expected {
        let c = contract(id);
        assert_eq!(c.id, id);
        assert!(c.identity_at_neutral, "{id:?} must have an identity");
        assert_eq!(c.monotonic_luma, monotonic, "{id:?} monotonicity");
        assert_eq!(c.invertible, invertible, "{id:?} invertibility");
    }
}

#[test]
fn sample_grid_covers_black_white_and_out_of_gamut() {
    let grid = sample_grid();
    assert!(grid.len() >= 64);
    assert!(grid.contains(&[0.0, 0.0, 0.0]));
    assert!(grid.contains(&[1.0, 1.0, 1.0]));
    assert!(grid.iter().any(|p| p.iter().any(|v| *v > 1.0)));
}

#[test]
fn identity_check_passes_on_the_identity() {
    check_identity(&Identity(StageId::B2WhiteBalance));
    check_identity(&Identity(StageId::C1ShadowsHighlights));
}

#[test]
#[should_panic(expected = "is not the identity")]
fn identity_check_catches_a_shift() {
    check_identity(&Shifted);
}

#[test]
fn monotonic_check_passes_on_a_gain() {
    check_monotonic(&Gain(StageId::B3Exposure));
    check_monotonic(&Gain(StageId::C2BlacksWhites));
}

#[test]
#[should_panic(expected = "luminance fell")]
fn monotonic_check_catches_a_fold() {
    check_monotonic(&Folded);
}

#[test]
fn invertibility_check_passes_on_a_gain() {
    check_invertible(&Gain(StageId::B3Exposure), IDENTITY_TOLERANCE);
}

#[test]
fn luma_uses_the_rec2020_coefficients() {
    assert!((luma([1.0, 0.0, 0.0]) - 0.2627).abs() < 1.0e-6);
    assert!((luma([0.0, 1.0, 0.0]) - 0.6780).abs() < 1.0e-6);
    assert!((luma([0.0, 0.0, 1.0]) - 0.0593).abs() < 1.0e-6);
    assert!((luma([1.0, 1.0, 1.0]) - 1.0).abs() < 1.0e-5);
}
