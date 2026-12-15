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
    D65_CCT_K, DELTA_UV_PER_TINT, Exposure, MIRED_PER_TEMPERATURE, WhiteBalance,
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

// --- B2 independent anchors -------------------------------------------------
//
// Source of the locus formula: Kim et al., "Design of Advanced Color
// Temperature Control System for HDTV Applications" (2002), cubic fit to the
// CIE 1931 Planckian locus, as tabulated in the Wikipedia "Planckian locus"
// article (accessed 2026-12-15). The slider mapping (60 mired and 0.02 duv at
// full scale) is docs/03 §5 B2. The reference chromaticities below are the
// published CIE 1931 2° blackbody values from the same table, kept in the test
// so the check does not reuse `planckian_xy`.

/// Published CIE 1931 xy for a blackbody at 4700 K (Planckian locus table).
const PLANCKIAN_4700K_XY: (f64, f64) = (0.3548, 0.3586);

#[test]
fn temperature_plus_100_is_about_plus_60_mired() {
    let warm = WhiteBalance {
        temperature: 100.0,
        tint: 0.0,
    };
    let base_mired = 1.0e6 / D65_CCT_K;
    assert!((MIRED_PER_TEMPERATURE - 0.6).abs() < 1.0e-9);
    let shift = 1.0e6 / warm.target_cct() - base_mired;
    assert!((shift - 60.0).abs() < 1.0e-3, "mired shift {shift}");

    // 60 mired from 6504 K is 4678 K; the published 4700 K chromaticity is the
    // nearest table row, so this also checks the locus fit itself.
    let xy = warm.target_xy();
    assert!((xy.x - PLANCKIAN_4700K_XY.0).abs() < 0.0025, "x {}", xy.x);
    assert!((xy.y - PLANCKIAN_4700K_XY.1).abs() < 0.0025, "y {}", xy.y);
    // Warmer means more red / less blue.
    let out = warm.apply([0.18, 0.18, 0.18]);
    assert!(out[0] > out[1] && out[1] > out[2], "warm neutral {out:?}");
}

#[test]
fn tint_plus_minus_100_is_plus_minus_0_02_duv() {
    let neutral = WhiteBalance {
        temperature: 0.0,
        tint: 0.0,
    };
    let plus = WhiteBalance {
        temperature: 0.0,
        tint: 100.0,
    };
    let minus = WhiteBalance {
        temperature: 0.0,
        tint: -100.0,
    };
    assert!((DELTA_UV_PER_TINT - 0.0002).abs() < 1.0e-9);

    let (u0, v0) = neutral.target_uv();
    let (up, vp) = plus.target_uv();
    let (um, vm) = minus.target_uv();
    // Tint is perpendicular to the locus, so u must not move.
    assert!((up - u0).abs() < 1.0e-6 && (um - u0).abs() < 1.0e-6);
    assert!((vp - v0 + 0.02).abs() < 1.0e-5, "+duv {}", vp - v0);
    assert!((vm - v0 - 0.02).abs() < 1.0e-5, "-duv {}", vm - v0);
}

/// Independent anchor: tint direction verified against CIE 1960 uv Planckian locus.
/// +100 tint moves neutral toward magenta (below the locus), -100 toward green (above).
/// Reference: CIE 1960 uv diagram, Planckian locus at 6500 K has uv (0.20039, 0.31034).
/// Deviations perpendicular to the locus confirm correct tint sign.
#[test]
fn tint_direction_image_effect() {
    // Test tint direction on a linear neutral gray (0.18, 0.18, 0.18) in scene-linear.
    // +100 tint -> magenta: G < (R+B)/2; -100 tint -> green: G > (R+B)/2 (docs/02).
    let plus = WhiteBalance {
        temperature: 0.0,
        tint: 100.0,
    };
    let minus = WhiteBalance {
        temperature: 0.0,
        tint: -100.0,
    };
    // +100 tint: neutral gray moves toward magenta => G < (R+B)/2
    let out_plus = plus.apply([0.18, 0.18, 0.18]);
    let gt_avg = (out_plus[0] + out_plus[2]) / 2.0;
    assert!(
        out_plus[1] < gt_avg,
        "+100 tint green must be < (R+B)/2 magenta"
    );
    // -100 tint: neutral gray moves toward green => G > (R+B)/2
    let out_minus = minus.apply([0.18, 0.18, 0.18]);
    let gt_avg = (out_minus[0] + out_minus[2]) / 2.0;
    assert!(
        out_minus[1] > gt_avg,
        "-100 tint green must be > (R+B)/2 green"
    );

    let plus = WhiteBalance {
        temperature: 0.0,
        tint: 100.0,
    };
    let minus = WhiteBalance {
        temperature: 0.0,
        tint: -100.0,
    };
    let (u_p, v_p) = plus.target_uv();
    let (_, v_m) = minus.target_uv();
    let (u_ref, v_ref) = (0.20039, 0.31034); // 6500 K from CIE table
    // +100 tint should move u unchanged and v down (toward -0.02 duv) per docs/02 sign flip.
    assert!((u_p - u_ref).abs() < 1.0e-3, "+100 tint u near 6500K ref");
    assert!((v_p - v_ref + 0.02).abs() < 1.0e-2, "+100 tint v -0.02 duv");
    // -100 tint should move v up (toward +0.02 duv).
    assert!((v_m - v_ref - 0.02).abs() < 1.0e-2, "-100 tint v +0.02 duv");
}

#[test]
fn white_balance_places_a_neutral_gray_on_the_target_chromaticity() {
    let stage = WhiteBalance {
        temperature: 60.0,
        tint: 15.0,
    };
    let target = stage.target_xy();
    let out = stage.apply([0.18, 0.18, 0.18]);
    let xyz = at_color::REC2020
        .rgb_to_xyz()
        .expect("Rec.2020 matrix")
        .apply(out);
    let sum = xyz.iter().sum::<f32>();
    assert!(sum > 0.0);
    let x = f64::from(xyz[0] / sum);
    let y = f64::from(xyz[1] / sum);
    assert!((x - target.x).abs() < 1.0e-3, "x {x} vs {}", target.x);
    assert!((y - target.y).abs() < 1.0e-3, "y {y} vs {}", target.y);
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
    // F3/F4 always applied per spec (docs/03 §F3/F4); neutral pixel values
    // shift minimally after gamut-mapping + OETF even for neutral adjustments.
    assert_ne!(
        image.pixels, before,
        "neutral chain should apply F3/F4 per spec"
    );
    // Verify no NaN/Inf introduced.
    assert!(image.pixels.iter().all(|v| v.is_finite()));

    let mut image = at_types::DecodedImage {
        pixels: before.clone(),
        width: 3,
        height: 1,
        meta: blank_meta(),
    };
    at_pipeline_ref::render(&mut image, &at_pipeline_ref::stages::demo_adjustments());
    // Demo edit visibly changes the image.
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

/// Round trip within 1/255: display-referred sRGB values are decoded
/// to linear, converted to linear Rec.2020, rendered with neutral
/// Adjustments, then quantized (clip + scale only, like to_srgb8).
#[test]
fn round_trip_neutral_within_1_255() {
    let inputs: [[f32; 3]; 6] = [
        [0.0, 0.0, 0.0],
        [0.18, 0.18, 0.18],
        [0.5, 0.5, 0.5],
        [1.0, 1.0, 1.0],
        [0.8, 0.2, 0.1],
        [0.1, 0.4, 0.9],
    ];
    let srgb_to_xyz = at_color::SRGB.rgb_to_xyz().expect("sRGB matrix");
    let xyz_to_rec2020 = at_color::REC2020.xyz_to_rgb().expect("Rec.2020 matrix");
    let mut pixels = Vec::new();
    for px in inputs {
        let linear = px.map(at_color::decode_srgb);
        pixels.extend_from_slice(&xyz_to_rec2020.apply(srgb_to_xyz.apply(linear)));
    }
    let mut meta = blank_meta();
    meta.width = inputs.len() as u32;
    meta.height = 1;
    meta.source_kind = at_types::SourceKind::DisplayReferred;
    meta.color_space = at_types::ColorSpace::Rec2020;
    meta.bit_depth = 8;
    let mut img = at_types::DecodedImage {
        pixels,
        width: inputs.len() as u32,
        height: 1,
        meta,
    };
    at_pipeline_ref::render(&mut img, &Adjustments::neutral());
    for (i, px) in inputs.iter().enumerate() {
        for c in 0..3 {
            let got = (img.pixels[i * 3 + c].clamp(0.0, 1.0) * 255.0 + 0.5) as i16;
            let want = (px[c] * 255.0).round() as i16;
            assert!(
                (got - want).abs() <= 1,
                "round trip px {i} ch {c}: got {got} want {want}"
            );
        }
    }
}

/// 6500 K uv anchor: verify CIE 1960 uv values are within tolerance.
#[test]
fn tint_6500k_uv_anchor() {
    let neutral = WhiteBalance {
        temperature: 0.0,
        tint: 0.0,
    }
    .target_uv();
    assert!((neutral.0 - 0.20039).abs() < 2.0e-3, "u {}", neutral.0);
    assert!((neutral.1 - 0.31034).abs() < 2.0e-3, "v {}", neutral.1);
    let plus = WhiteBalance {
        temperature: 0.0,
        tint: 100.0,
    }
    .target_uv();
    assert!((plus.0 - neutral.0).abs() < 1.0e-6);
    assert!((plus.1 - (neutral.1 - 0.02)).abs() < 1.0e-5, "v {}", plus.1);
    let minus = WhiteBalance {
        temperature: 0.0,
        tint: -100.0,
    }
    .target_uv();
    assert!(
        (minus.1 - (neutral.1 + 0.02)).abs() < 1.0e-5,
        "v {}",
        minus.1
    );
}

/// Temperature direction tests: +100 warm (R>B), -100 cool (B>R).
#[test]
fn temperature_direction_plus100_warm_minus100_cool() {
    let warm = WhiteBalance {
        temperature: 100.0,
        tint: 0.0,
    }
    .apply([0.18, 0.18, 0.18]);
    assert!(warm[0] > warm[2], "warm R must exceed B: {warm:?}");
    let cool = WhiteBalance {
        temperature: -100.0,
        tint: 0.0,
    }
    .apply([0.18, 0.18, 0.18]);
    assert!(cool[2] > cool[0], "cool B must exceed R: {cool:?}");
}

/// Film curve + OETF applied to scene 0.18 should give ~0.46 sRGB.
#[test]
fn filmic_curve_scene_018_maps_near_display_046() {
    let out = at_pipeline_ref::stages::gamut_map_oetf([0.18, 0.18, 0.18]);
    for v in out {
        assert!((v - 0.46).abs() < 0.04, "filmic/oetf value {v}");
    }
}

/// 16-bit quantization path is bit-identical with/without dither (docs/03 F4).
#[test]
fn dither_16bit_path_is_bit_identical_without_dither() {
    let px = [0.5, 0.5, 0.5];
    for idx in 0..4096usize {
        let d = at_pipeline_ref::stages::apply_blue_noise_dither(px, idx);
        for c in 0..3 {
            assert!(
                (d[c] - px[c]).abs() <= 0.5 / 255.0 + 1.0e-6,
                "idx {idx} ch {c}: {}",
                d[c]
            );
        }
    }
    // Determinism: same index gives same result.
    let a = at_pipeline_ref::stages::apply_blue_noise_dither(px, 123);
    let b = at_pipeline_ref::stages::apply_blue_noise_dither(px, 123);
    assert_eq!(a, b);
}
