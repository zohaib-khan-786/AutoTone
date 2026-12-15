//! P1-2 stage acceptance: identity, monotonicity, invertibility and pinned
//! numbers for B3, B2, C2 and C3 (docs/03 §5, §8).
//!
//! Every stage is checked with the harness from `at_pipeline_ref::stage`, so a
//! new stage only needs its own struct and these three calls.

use at_pipeline_ref::stage::{
    IDENTITY_TOLERANCE, Stage, check_identity, check_invertible, check_monotonic, luma,
};
use at_pipeline_ref::stages::{
    BLACKS_POINT_PER_SLIDER, BlacksWhites, CONTRAST_GAMMA_PER_SLIDER, CONTRAST_PIVOT, Contrast,
    Exposure, WhiteBalance,
};
use at_types::Adjustments;

#[test]
fn exposure_identity_monotone_invertible() {
    check_identity(&Exposure { ev: 0.0 });
    check_monotonic(&Exposure { ev: 0.75 });
    check_invertible(&Exposure { ev: 1.3 }, IDENTITY_TOLERANCE);
}

#[test]
fn exposure_doubles_at_plus_one_stop() {
    let out = Exposure { ev: 1.0 }.apply([0.1, 0.2, 0.3]);
    for (got, want) in out.iter().zip([0.2f32, 0.4, 0.6]) {
        assert!((got - want).abs() < 1.0e-6, "{out:?}");
    }
}

#[test]
fn white_balance_neutral_is_the_exact_identity() {
    let stage = WhiteBalance {
        temperature: 0.0,
        tint: 0.0,
    };
    assert!(stage.is_neutral());
    assert_eq!(stage.apply([0.1, 0.2, 0.3]), [0.1, 0.2, 0.3]);
    check_identity(&stage);
}

#[test]
fn white_balance_moves_the_white_point_and_is_invertible() {
    // Positive temperature is warmer: red up, blue down on a neutral.
    let warm = WhiteBalance {
        temperature: 40.0,
        tint: 0.0,
    };
    let out = warm.apply([1.0, 1.0, 1.0]);
    assert!(out[0] > out[1] && out[1] > out[2], "warm neutral {out:?}");
    // Luminance of the neutral is preserved by construction.
    assert!((luma(out) - 1.0).abs() < 1.0e-4, "luma {out:?}");

    // Negative temperature is cooler: the other way round.
    let cool = WhiteBalance {
        temperature: -40.0,
        tint: 0.0,
    };
    let out = cool.apply([1.0, 1.0, 1.0]);
    assert!(out[2] > out[1] && out[1] > out[0], "cool neutral {out:?}");

    check_invertible(&warm, 1.0e-4);
    check_invertible(
        &WhiteBalance {
            temperature: -35.0,
            tint: 22.0,
        },
        1.0e-4,
    );
}

#[test]
fn blacks_whites_identity_monotone_invertible() {
    let neutral = BlacksWhites {
        blacks: 0.0,
        whites: 0.0,
    };
    assert_eq!(neutral.points(), (0.0, 1.0));
    check_identity(&neutral);
    check_monotonic(&BlacksWhites {
        blacks: 30.0,
        whites: 25.0,
    });
    check_invertible(
        &BlacksWhites {
            blacks: 30.0,
            whites: 25.0,
        },
        IDENTITY_TOLERANCE,
    );
}

#[test]
fn blacks_points_follow_the_spec_coefficients() {
    // docs/03 §5 C2: bp = −0.02·(blacks/100), wp = 1 − 0.25·(whites/100).
    let (bp, wp) = BlacksWhites {
        blacks: 50.0,
        whites: 40.0,
    }
    .points();
    assert!((bp - (-0.01)).abs() < 1.0e-6, "bp {bp}");
    assert!((wp - 0.9).abs() < 1.0e-6, "wp {wp}");
    assert!((BLACKS_POINT_PER_SLIDER - 0.0002).abs() < 1.0e-9);

    // The separation floor keeps the mapping finite.
    let (bp, wp) = BlacksWhites {
        blacks: -100.0,
        whites: 100.0,
    }
    .points();
    assert!(wp - bp >= 0.4 - 1.0e-6, "separation {} ", wp - bp);
}

#[test]
fn contrast_identity_monotone_invertible() {
    check_identity(&Contrast {
        contrast: 0.0,
        pivot: CONTRAST_PIVOT,
    });
    check_monotonic(&Contrast {
        contrast: 40.0,
        pivot: CONTRAST_PIVOT,
    });
    check_invertible(
        &Contrast {
            contrast: 40.0,
            pivot: CONTRAST_PIVOT,
        },
        1.0e-5,
    );
}

#[test]
fn contrast_gamma_follows_the_spec() {
    assert!((CONTRAST_PIVOT - 0.18).abs() < 1.0e-9);
    assert!((CONTRAST_GAMMA_PER_SLIDER - 0.005).abs() < 1.0e-9);
    let c = Contrast {
        contrast: 100.0,
        pivot: CONTRAST_PIVOT,
    };
    assert!((c.gamma() - 1.5).abs() < 1.0e-6);

    // 0.18·4^1.5 = 1.44, ratio-applied to a neutral of Y = 0.72.
    let out = c.apply([0.72, 0.72, 0.72]);
    for got in out {
        assert!((got - 1.44).abs() < 1.0e-4, "{out:?}");
    }
}

#[test]
fn neutral_chain_is_a_bitwise_identity_and_the_demo_edit_is_not() {
    let before: Vec<f32> = sample_pixels();
    let mut image = at_types::DecodedImage {
        pixels: before.clone(),
        width: 3,
        height: 1,
        meta: blank_meta(),
    };
    at_pipeline_ref::render(&mut image, &Adjustments::neutral());
    assert_eq!(image.pixels, before, "neutral chain changed a pixel");

    let mut image = at_types::DecodedImage {
        pixels: before.clone(),
        width: 3,
        height: 1,
        meta: blank_meta(),
    };
    at_pipeline_ref::render(&mut image, &at_pipeline_ref::stages::demo_adjustments());
    assert_ne!(image.pixels, before, "demo edit left the image unchanged");
    assert!(image.pixels.iter().all(|v| v.is_finite()));
}

fn blank_meta() -> at_types::ImageMeta {
    at_types::ImageMeta {
        camera_make: None,
        camera_model: None,
        iso: None,
        exposure_time: None,
        f_number: None,
        focal_length: None,
        orientation: at_types::Orientation::default(),
        source_kind: at_types::SourceKind::default(),
        color_space: at_types::ColorSpace::default(),
        as_shot_wb: None,
        black_level: None,
        white_level: None,
        cfa_pattern: None,
        width: 3,
        height: 1,
        bit_depth: 8,
        has_icc: false,
        capture_datetime: None,
        exposure_baseline_ev: None,
    }
}

fn sample_pixels() -> Vec<f32> {
    vec![
        0.0, 0.0, 0.0, //
        0.18, 0.18, 0.18, //
        0.8, 0.2, 0.1,
    ]
}
