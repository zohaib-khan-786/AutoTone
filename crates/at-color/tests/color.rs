//! P0-6 acceptance tests — docs/03 §1 "Color foundations".
//!
//! The spec lines each group of tests answers, quoted verbatim:
//!
//! - "Compute RGB→XYZ from primaries and white in `at-color` (do not hand-type
//!   matrices); unit-test against known values (e.g. Rec.2020 Y row ≈ 0.2627,
//!   0.6780, 0.0593)."
//! - "OKLab (Ottosson): XYZ(D65) → LMS via M1, cube root, → Lab via M2.
//!   Implement from the published definition; tests: white → L=1, a=b=0;
//!   round-trip error < 1e-5; sRGB red/green/blue match reference values."
//! - "Gamut mapping: … reducing OKLCH chroma at constant L and h (binary
//!   search, ≤ 12 iterations) …"
//! - docs/09 §5 item 8: "Gamut map: output always within [0,1] (after OETF);
//!   hue preserved within 2° for in-range chroma reductions."
//! - docs/09 §5 item 4: "No NaN/Inf for random pixels in [−0.1, 100] × random
//!   params."

use at_color::{
    ADOBE_RGB, Chromaticity, D50, D65, DISPLAY_P3, GAMUT_EPSILON, MAX_GAMUT_ITERATIONS, OkLab,
    OkLch, REC2020, RgbPrimaries, SRGB, bradford_adapt, decode_srgb, encode_srgb, is_in_gamut,
    map_to_gamut, oklab_to_xyz, reduce_chroma, xyz_to_oklab,
};
use proptest::prelude::*;

/// White as XYZ with Y = 1, derived from a space's white chromaticity.
fn white_xyz(p: &RgbPrimaries) -> [f32; 3] {
    let w = p.white;
    [(w.x / w.y) as f32, 1.0, ((1.0 - w.x - w.y) / w.y) as f32]
}

/// Encoded sRGB → OKLab through the reference primaries.
fn srgb_to_oklab(rgb: [f32; 3]) -> OkLab {
    let linear = rgb.map(decode_srgb);
    let m = SRGB
        .rgb_to_xyz()
        .expect("sRGB primaries are non-degenerate");
    xyz_to_oklab(m.apply(linear))
}

fn hue_delta(a: f32, b: f32) -> f32 {
    let d = (a - b).abs() % 360.0;
    if d > 180.0 { 360.0 - d } else { d }
}

// ---------------------------------------------------------------------------
// Primaries → matrices (computed, not typed)
// ---------------------------------------------------------------------------

#[test]
fn rec2020_luminance_row_matches_spec() {
    // docs/03 §9... line 9: "Luminance coefficients (Rec.2020):
    // Y = 0.2627 R + 0.6780 G + 0.0593 B."
    let m = REC2020
        .rgb_to_xyz()
        .expect("Rec.2020 primaries are non-degenerate");
    let y_row = [m.m[3], m.m[4], m.m[5]];
    let expected = [0.2627_f32, 0.6780, 0.0593];
    for (i, (got, want)) in y_row.iter().zip(expected).enumerate() {
        assert!(
            (got - want).abs() < 1.0e-4,
            "Rec.2020 Y row[{i}] = {got}, expected ≈ {want} (docs/03 §1)"
        );
    }
}

#[test]
fn srgb_to_xyz_matches_published_matrix() {
    // Reference: sRGB→XYZ computed from the same primaries + D65 (f64).
    let reference = [
        0.412_390_799_265_959_34,
        0.357_584_339_383_878,
        0.180_480_788_401_834_3,
        0.212_639_005_871_510_27,
        0.715_168_678_767_756,
        0.072_192_315_360_733_71,
        0.019_330_818_715_591_82,
        0.119_194_779_794_625_98,
        0.950_532_152_249_660_7,
    ];
    let m = SRGB
        .rgb_to_xyz()
        .expect("sRGB primaries are non-degenerate");
    for (i, (got, want)) in m.m.iter().zip(reference).enumerate() {
        let want = want as f32;
        assert!(
            (got - want).abs() < 1.0e-5,
            "sRGB→XYZ[{i}] = {got}, reference {want} (diff {})",
            (got - want).abs()
        );
    }
}

#[test]
fn matrix_columns_reproduce_the_primaries() {
    // If the matrices are really computed from the chromaticities, converting
    // each unit vector back to xy must give the primary that went in.
    let spaces: [(&str, RgbPrimaries, [Chromaticity; 3]); 3] = [
        ("sRGB", SRGB, [SRGB.red, SRGB.green, SRGB.blue]),
        (
            "Display P3",
            DISPLAY_P3,
            [DISPLAY_P3.red, DISPLAY_P3.green, DISPLAY_P3.blue],
        ),
        (
            "Rec.2020",
            REC2020,
            [REC2020.red, REC2020.green, REC2020.blue],
        ),
    ];
    for (name, space, primaries) in spaces {
        let m = space.rgb_to_xyz().expect("primaries are non-degenerate");
        for (i, want) in primaries.iter().enumerate() {
            let xyz = m.apply([
                if i == 0 { 1.0 } else { 0.0 },
                if i == 1 { 1.0 } else { 0.0 },
                if i == 2 { 1.0 } else { 0.0 },
            ]);
            let sum = xyz[0] + xyz[1] + xyz[2];
            let x = xyz[0] / sum;
            let y = xyz[1] / sum;
            assert!(
                (x - want.x as f32).abs() < 1.0e-4 && (y - want.y as f32).abs() < 1.0e-4,
                "{name} primary {i} round-tripped to xy=({x}, {y}), want ({}, {})",
                want.x,
                want.y
            );
        }
    }
}

#[test]
fn xyz_to_rgb_inverts_rgb_to_xyz() {
    for (name, space) in [
        ("sRGB", SRGB),
        ("Display P3", DISPLAY_P3),
        ("Rec.2020", REC2020),
    ] {
        let to_xyz = space.rgb_to_xyz().expect("primaries are non-degenerate");
        let to_rgb = space.xyz_to_rgb().expect("primaries are non-degenerate");
        let identity = to_xyz.product(to_rgb);
        let err = identity.distance_from_identity();
        assert!(
            err < 1.0e-5,
            "{name}: xyz→rgb·rgb→xyz off identity by {err}"
        );
    }
}

#[test]
fn degenerate_primaries_return_none_instead_of_panicking() {
    let dead = RgbPrimaries {
        red: Chromaticity { x: 0.64, y: 0.33 },
        green: Chromaticity { x: 0.30, y: 0.60 },
        blue: Chromaticity { x: 0.15, y: 0.0 }, // y = 0 → division by zero
        white: D65,
    };
    assert!(dead.rgb_to_xyz().is_none());
    assert!(dead.xyz_to_rgb().is_none());

    // Three coincident primaries: singular system, still no panic.
    let p = Chromaticity { x: 0.30, y: 0.60 };
    let collapsed = RgbPrimaries {
        red: p,
        green: p,
        blue: p,
        white: D65,
    };
    assert!(collapsed.rgb_to_xyz().is_none());
    assert!(collapsed.xyz_to_rgb().is_none());
}

#[test]
fn all_working_spaces_share_d65() {
    // docs/03 §1: "white D65 (0.3127, 0.3290)".
    for space in [SRGB, DISPLAY_P3, REC2020] {
        assert_eq!(space.white, D65);
        assert_eq!(
            D65,
            Chromaticity {
                x: 0.3127,
                y: 0.3290
            }
        );
    }
}

// ---------------------------------------------------------------------------
// OKLab
// ---------------------------------------------------------------------------

#[test]
fn oklab_white_is_neutral() {
    // docs/03 §1: "tests: white → L=1, a=b=0".
    //
    // Tolerance note: with the CSS Color 4 recalculated M1/M2 (see oklab.rs)
    // the matrices are fitted to exactly this white — xy (0.3127, 0.3290) →
    // XYZ (0.950456, 1.0, 1.089058) — so a and b come out at f32 zero.
    // Measured: L = 1.0, a = 0.0, b = −1.7e-8. Pinned at 1e-6, four orders
    // tighter than the 5e-4 the original Ottosson constants needed
    // (residual b ≈ −1.23e-4).
    let lab = xyz_to_oklab(white_xyz(&SRGB));
    assert!(
        (lab.l - 1.0).abs() < 1.0e-6,
        "white L = {}, expected 1 ± 1e-6",
        lab.l
    );
    assert!(lab.a.abs() < 1.0e-6, "white a = {}, expected 0", lab.a);
    assert!(lab.b.abs() < 1.0e-6, "white b = {}, expected 0", lab.b);
}

#[test]
fn oklab_matches_published_xyz_pairs() {
    // Ottosson's published XYZ → OKLab table, given to 3 decimals, so the
    // tolerance is 1e-3.
    let cases: [([f32; 3], [f32; 3]); 4] = [
        ([0.950, 1.000, 1.089], [1.000, 0.000, 0.000]),
        ([1.0, 0.0, 0.0], [0.450, 1.236, -0.019]),
        ([0.0, 1.0, 0.0], [0.922, -0.671, 0.263]),
        ([0.0, 0.0, 1.0], [0.153, -1.415, -0.449]),
    ];
    for (xyz, want) in cases {
        let got = xyz_to_oklab(xyz);
        let want = OkLab {
            l: want[0],
            a: want[1],
            b: want[2],
        };
        for (label, g, w) in [
            ("l", got.l, want.l),
            ("a", got.a, want.a),
            ("b", got.b, want.b),
        ] {
            assert!(
                (g - w).abs() < 1.0e-3,
                "xyz {xyz:?} → {label} = {g}, published {w}"
            );
        }
    }
}

#[test]
fn oklab_srgb_values_match_references() {
    // Reference OKLab of the sRGB secondaries (6 dp), the values docs/03 §1
    // means by "sRGB red/green/blue match reference values".
    //
    // Tolerance: the references assume white XYZ (0.95047, 1.0, 1.08883);
    // ours is the docs/03 §1 D65 (0.3127, 0.3290) → (0.950456, 1.0,
    // 1.089058). With the CSS Color 4 recalculated M1/M2 (see oklab.rs)
    // fitted to exactly that white, the systematic offset is gone:
    // measured worst deviation over this table is 4.8e-7 (green, a-axis),
    // down from 1.2e-4 with Ottosson's original constants. 1e-5 pins the
    // colour to sub-1e-5 while leaving headroom for f32 rounding.
    let cases: [([f32; 3], [f32; 3]); 8] = [
        ([1.0, 1.0, 1.0], [1.000000, 0.000000, 0.000000]),
        ([1.0, 0.0, 0.0], [0.627955, 0.224863, 0.125846]),
        ([0.0, 1.0, 0.0], [0.866440, -0.233888, 0.179498]),
        ([0.0, 0.0, 1.0], [0.452014, -0.032457, -0.311528]),
        ([0.0, 1.0, 1.0], [0.905399, -0.149444, -0.039398]),
        ([1.0, 0.0, 1.0], [0.701674, 0.274566, -0.169156]),
        ([1.0, 1.0, 0.0], [0.967983, -0.071369, 0.198570]),
        ([0.0, 0.0, 0.0], [0.000000, 0.000000, 0.000000]),
    ];
    for (rgb, want) in cases {
        let got = srgb_to_oklab(rgb);
        let want = OkLab {
            l: want[0],
            a: want[1],
            b: want[2],
        };
        for (label, g, w) in [
            ("l", got.l, want.l),
            ("a", got.a, want.a),
            ("b", got.b, want.b),
        ] {
            assert!(
                (g - w).abs() < 1.0e-5,
                "sRGB {rgb:?} → {label} = {g}, reference {w} (diff {})",
                (g - w).abs()
            );
        }
    }
}

#[test]
fn oklab_round_trip_error_below_1e_5() {
    // docs/03 §1: "round-trip error < 1e-5". XYZ grid, both directions.
    let mut worst = 0.0f32;
    let values: Vec<f32> = (0..10).map(|i| -0.5 + i as f32 * 0.25).collect();
    for &x in &values {
        for &y in &values {
            for &z in &values {
                let xyz = [x, y, z];
                let back = oklab_to_xyz(xyz_to_oklab(xyz));
                for (g, w) in back.iter().zip(xyz) {
                    worst = worst.max((g - w).abs());
                }
            }
        }
    }
    assert!(worst < 1.0e-5, "worst round-trip error {worst} ≥ 1e-5");
}

#[test]
fn oklab_round_trip_from_lab_error_below_1e_5() {
    // The reverse direction, over OKLab colours actually reachable from
    // in-gamut linear RGB. Measured worst: 3e-7.
    //
    // Why not arbitrary OKLab here: where an LMS component crosses zero the
    // cube root has an infinite derivative, so the f32 quantisation of the
    // XYZ interface (±1e-7 absolute) is amplified up to ~cbrt(1e-7) ≈ 5e-3
    // in that component. That is a property of the f32 working precision
    // mandated by docs/03 §7, not of the matrices — see the note in
    // `at_color::oklab`. The XYZ → OKLab → XYZ direction above, which the
    // spec's "round-trip error < 1e-5" names, is unaffected because the cube
    // compresses the error straight back.
    let m = SRGB
        .rgb_to_xyz()
        .expect("sRGB primaries are non-degenerate");
    let mut worst = 0.0f32;
    for r in 0..=4 {
        for g in 0..=4 {
            for b in 0..=4 {
                let rgb = [r as f32 / 4.0, g as f32 / 4.0, b as f32 / 4.0];
                let lab = xyz_to_oklab(m.apply(rgb));
                let back = xyz_to_oklab(oklab_to_xyz(lab));
                for (g, w) in [back.l, back.a, back.b].iter().zip([lab.l, lab.a, lab.b]) {
                    worst = worst.max((g - w).abs());
                }
            }
        }
    }
    assert!(worst < 1.0e-5, "worst lab round-trip error {worst} ≥ 1e-5");
}

#[test]
fn oklch_round_trips_to_the_same_lab() {
    let cases = [
        OkLab {
            l: 0.5,
            a: 0.1,
            b: -0.2,
        },
        OkLab {
            l: 0.9,
            a: -0.3,
            b: 0.05,
        },
        OkLab {
            l: 0.0,
            a: 0.0,
            b: 0.0,
        },
    ];
    for lab in cases {
        let lch = OkLch::from_lab(lab);
        let back = lch.to_lab();
        assert!((back.l - lab.l).abs() < 1.0e-5);
        assert!(
            (back.a - lab.a).abs() < 1.0e-5,
            "a: {} vs {}",
            back.a,
            lab.a
        );
        assert!(
            (back.b - lab.b).abs() < 1.0e-5,
            "b: {} vs {}",
            back.b,
            lab.b
        );
    }
    // Hue is normalised into [0, 360).
    let lch = OkLch {
        l: 0.5,
        c: 0.1,
        h: -30.0,
    };
    let lab = lch.to_lab();
    assert!((lab.hue_degrees() - 330.0).abs() < 1.0e-3);
}

// ---------------------------------------------------------------------------
// Transfer functions
// ---------------------------------------------------------------------------

#[test]
fn srgb_transfer_matches_reference_values() {
    // IEC 61966-2-1 anchors.
    assert_eq!(encode_srgb(0.0), 0.0);
    assert_eq!(encode_srgb(1.0), 1.0);
    assert_eq!(decode_srgb(0.0), 0.0);
    assert_eq!(decode_srgb(1.0), 1.0);
    let e = encode_srgb(0.5);
    assert!(
        (e - 0.735356).abs() < 1.0e-5,
        "encode(0.5) = {e}, reference 0.735356"
    );
    let d = decode_srgb(0.5);
    assert!(
        (d - 0.214041).abs() < 1.0e-5,
        "decode(0.5) = {d}, reference 0.214041"
    );
    // Continuity at the piecewise breakpoint (docs/03 §1 "piecewise").
    let below = encode_srgb(0.0031308);
    let above = encode_srgb(0.0031309);
    assert!(
        (below - above).abs() < 1.0e-5,
        "seam at breakpoint: {below} vs {above}"
    );
    // Linear segment slope is exactly 12.92.
    assert!((encode_srgb(0.001) - 12.92 * 0.001).abs() < 1.0e-6);
}

#[test]
fn srgb_transfer_round_trips_and_stays_monotone() {
    let mut prev = -1.0f32;
    let mut x = 0.0f32;
    while x <= 1.0 {
        let encoded = encode_srgb(x);
        assert!(
            (0.0..=1.0).contains(&encoded),
            "encode({x}) = {encoded} outside [0,1]"
        );
        assert!(encoded > prev, "encode not monotone at {x}");
        prev = encoded;
        let back = decode_srgb(encoded);
        assert!((back - x).abs() < 1.0e-5, "decode(encode({x})) = {back}");
        x += 0.001;
    }
}

#[test]
fn transfer_functions_map_non_finite_to_zero() {
    // docs/09 §5 item 4: no NaN/Inf may escape a stage.
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(encode_srgb(bad), 0.0);
        assert_eq!(decode_srgb(bad), 0.0);
    }
    // Out-of-range inputs clamp rather than extrapolate.
    assert_eq!(encode_srgb(-0.5), 0.0);
    assert_eq!(encode_srgb(2.0), 1.0);
    assert_eq!(decode_srgb(-0.5), 0.0);
    assert_eq!(decode_srgb(2.0), 1.0);
}

// ---------------------------------------------------------------------------
// Gamut mapping
// ---------------------------------------------------------------------------

#[test]
fn gamut_map_output_stays_within_the_unit_interval() {
    // docs/09 §5 item 8: "output always within [0,1] (after OETF)".
    for space in [SRGB, DISPLAY_P3, REC2020] {
        for li in 0..=10 {
            let l = li as f32 / 10.0;
            for hdeg in (0..360).step_by(15) {
                let h = (hdeg as f32).to_radians();
                for c in [0.0_f32, 0.05, 0.1, 0.2, 0.4, 0.8] {
                    let lab = OkLab {
                        l,
                        a: c * h.cos(),
                        b: c * h.sin(),
                    };
                    let (mapped, steps) = reduce_chroma(lab, &space);
                    assert!(steps <= MAX_GAMUT_ITERATIONS, "{steps} steps > budget");
                    assert!(
                        is_in_gamut(mapped, &space),
                        "mapped {mapped:?} outside gamut (±{GAMUT_EPSILON})"
                    );
                    let rgb = space
                        .xyz_to_rgb()
                        .expect("primaries are non-degenerate")
                        .apply(oklab_to_xyz(mapped));
                    for ch in rgb {
                        let encoded = encode_srgb(ch);
                        assert!(
                            (0.0..=1.0).contains(&encoded),
                            "encoded {encoded} outside [0,1] for l={l} h={hdeg} c={c}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn gamut_map_preserves_hue_within_2_degrees() {
    // docs/09 §5 item 8: "hue preserved within 2° for in-range chroma
    // reductions". Chroma reduction scales a and b together, so hue is
    // preserved by construction; this pins it down numerically.
    for space in [SRGB, DISPLAY_P3, REC2020] {
        for li in 1..10 {
            let l = li as f32 / 10.0;
            for hdeg in (0..360).step_by(15) {
                let h = (hdeg as f32).to_radians();
                for c in [0.1_f32, 0.3, 0.6, 1.0] {
                    let lab = OkLab {
                        l,
                        a: c * h.cos(),
                        b: c * h.sin(),
                    };
                    let (mapped, _) = reduce_chroma(lab, &space);
                    if mapped.chroma() < 1.0e-3 {
                        continue; // hue is undefined on the neutral axis
                    }
                    let delta = hue_delta(lab.hue_degrees(), mapped.hue_degrees());
                    assert!(
                        delta <= 2.0,
                        "hue moved {delta}° for l={l} h={hdeg} c={c} in {:?}",
                        space.white
                    );
                }
            }
        }
    }
}

#[test]
fn gamut_map_is_free_for_in_gamut_colours_and_within_budget() {
    // sRGB red is inside the sRGB gamut: zero iterations, byte-identical.
    let red = srgb_to_oklab([1.0, 0.0, 0.0]);
    let (mapped, steps) = reduce_chroma(red, &SRGB);
    assert_eq!(steps, 0);
    assert_eq!(mapped, red);

    // A neutral never needs chroma reduction.
    for l in [0.0_f32, 0.5, 1.0] {
        let (mapped, steps) = reduce_chroma(OkLab::gray(l), &REC2020);
        assert_eq!(steps, 0);
        assert_eq!(mapped.l, l);
    }

    // Out-of-gamut colours converge inside the 12-iteration budget.
    let hot = OkLab {
        l: 0.6,
        a: 0.4,
        b: -0.3,
    };
    let (mapped, steps) = reduce_chroma(hot, &SRGB);
    assert!(steps <= MAX_GAMUT_ITERATIONS);
    assert!(is_in_gamut(mapped, &SRGB));
}

#[test]
fn gamut_map_handles_extremes_without_panicking() {
    // Non-finite input collapses to black (docs/09 §5 item 4).
    let (mapped, steps) = reduce_chroma(
        OkLab {
            l: f32::NAN,
            a: f32::INFINITY,
            b: 0.1,
        },
        &SRGB,
    );
    assert_eq!(mapped, OkLab::gray(0.0));
    assert_eq!(steps, 0);

    // Lightness outside [0,1] is clamped first, then fits at any chroma.
    let (mapped, _) = reduce_chroma(
        OkLab {
            l: 3.0,
            a: 0.5,
            b: 0.5,
        },
        &SRGB,
    );
    assert_eq!(mapped.l, 1.0);
    assert!(is_in_gamut(mapped, &SRGB));
    let (mapped, _) = reduce_chroma(
        OkLab {
            l: -2.0,
            a: 0.5,
            b: 0.5,
        },
        &SRGB,
    );
    assert_eq!(mapped.l, 0.0);
    assert!(is_in_gamut(mapped, &SRGB));

    // map_to_gamut agrees with reduce_chroma's colour.
    let lab = OkLab {
        l: 0.5,
        a: 0.9,
        b: -0.9,
    };
    assert_eq!(map_to_gamut(lab, &SRGB), reduce_chroma(lab, &SRGB).0);
}

// ---------------------------------------------------------------------------
// Chromatic adaptation (ICC D50 connection space)
// ---------------------------------------------------------------------------

#[test]
fn bradford_maps_one_white_to_the_other() {
    let adapt = bradford_adapt(D65, D50).expect("adaptation matrix");
    let d65_white = white_xyz(&SRGB);
    let adapted = adapt.apply(d65_white);
    let d50_white = white_xyz(&RgbPrimaries {
        red: SRGB.red,
        green: SRGB.green,
        blue: SRGB.blue,
        white: D50,
    });
    for (got, want) in adapted.iter().zip(d50_white) {
        assert!(
            (got - want).abs() < 1.0e-4,
            "adapted white {adapted:?}, want {d50_white:?}"
        );
    }
    // And back: the round trip is the identity within f32 rounding.
    let back = bradford_adapt(D50, D65)
        .expect("adaptation matrix")
        .apply(adapted);
    for (got, want) in back.iter().zip(d65_white) {
        assert!((got - want).abs() < 1.0e-4, "round trip {back:?}");
    }
}

#[test]
fn adobe_rgb_primary_chromaticities_match_the_space() {
    let m = ADOBE_RGB
        .rgb_to_xyz()
        .expect("Adobe RGB primaries are non-degenerate");
    for (i, want) in [ADOBE_RGB.red, ADOBE_RGB.green, ADOBE_RGB.blue]
        .iter()
        .enumerate()
    {
        let mut unit = [0.0f32; 3];
        unit[i] = 1.0;
        let xyz = m.apply(unit);
        let sum = xyz[0] + xyz[1] + xyz[2];
        let (x, y) = (xyz[0] / sum, xyz[1] / sum);
        assert!(
            (x - want.x as f32).abs() < 1.0e-4 && (y - want.y as f32).abs() < 1.0e-4,
            "Adobe RGB primary {i}: ({x}, {y}), want ({}, {})",
            want.x,
            want.y
        );
    }
    assert_eq!(ADOBE_RGB.white, D65);
}

// ---------------------------------------------------------------------------
// Property tests (docs/09 §5)
// ---------------------------------------------------------------------------

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn prop_oklab_round_trip_below_1e_5(
        x in -1.0f32..2.0,
        y in -1.0f32..2.0,
        z in -1.0f32..2.0,
    ) {
        // docs/03 §1: "round-trip error < 1e-5".
        let xyz = [x, y, z];
        let back = oklab_to_xyz(xyz_to_oklab(xyz));
        for (g, w) in back.iter().zip(xyz) {
            prop_assert!((g - w).abs() < 1.0e-5, "xyz {xyz:?} → {back:?}");
        }
    }

    #[test]
    fn prop_srgb_transfer_round_trip(linear in 0.0f32..1.0) {
        let back = decode_srgb(encode_srgb(linear));
        prop_assert!((back - linear).abs() < 1.0e-5, "{linear} → {back}");
        let encoded = encode_srgb(linear);
        prop_assert!((0.0..=1.0).contains(&encoded));
    }

    #[test]
    fn prop_gamut_map_output_in_range_and_hue_stable(
        l in -0.5f32..1.5,
        a in -1.0f32..1.0,
        b in -1.0f32..1.0,
    ) {
        let lab = OkLab { l, a, b };
        for space in [SRGB, DISPLAY_P3, REC2020] {
            let (mapped, steps) = reduce_chroma(lab, &space);
            prop_assert!(mapped.is_finite(), "mapped {mapped:?} not finite");
            prop_assert!(steps <= MAX_GAMUT_ITERATIONS);
            prop_assert!(is_in_gamut(mapped, &space), "{mapped:?} not in gamut");
            if lab.chroma() > 1.0e-3 && mapped.chroma() > 1.0e-3 {
                prop_assert!(
                    hue_delta(lab.hue_degrees(), mapped.hue_degrees()) <= 2.0,
                    "hue drifted for {lab:?} → {mapped:?}"
                );
            }
        }
    }

    #[test]
    fn prop_no_nan_for_random_pixels_and_params(
        // docs/09 §5 item 4: "random pixels in [−0.1, 100]".
        r in -0.1f32..100.0,
        g in -0.1f32..100.0,
        bl in -0.1f32..100.0,
        l in -0.5f32..1.5,
        a in -1.0f32..1.0,
        b in -1.0f32..1.0,
    ) {
        let linear = [r, g, bl];
        for ch in linear {
            prop_assert!(decode_srgb(ch).is_finite());
            prop_assert!(encode_srgb(ch).is_finite());
        }
        let lab = xyz_to_oklab(linear);
        prop_assert!(lab.is_finite(), "oklab {lab:?} not finite");
        prop_assert!(oklab_to_xyz(lab).iter().all(|v| v.is_finite()));
        let mapped = map_to_gamut(OkLab { l, a, b }, &SRGB);
        prop_assert!(mapped.is_finite(), "mapped {mapped:?} not finite");
    }

    #[test]
    fn prop_random_primaries_never_panic_and_invert(
        // Well-separated, physically valid boxes (x + y ≤ 1) so the systems
        // stay well-conditioned; the singular cases are covered by the
        // explicit `degenerate_primaries_*` tests.
        rx in 0.50f64..0.70, ry in 0.20f64..0.30,
        gx in 0.15f64..0.35, gy in 0.50f64..0.65,
        bx in 0.05f64..0.20, by in 0.03f64..0.15,
    ) {
        // A degenerate set must return None, a valid one must invert; either
        // way no panic crosses the API (CLAUDE.md §6 rule 7).
        let p = RgbPrimaries {
            red: Chromaticity { x: rx, y: ry },
            green: Chromaticity { x: gx, y: gy },
            blue: Chromaticity { x: bx, y: by },
            white: D65,
        };
        if let (Some(to_xyz), Some(to_rgb)) = (p.rgb_to_xyz(), p.xyz_to_rgb()) {
            let err = to_xyz.product(to_rgb).distance_from_identity();
            prop_assert!(err < 1.0e-4, "inverse off identity by {err}");
            prop_assert!(to_xyz.m.iter().all(|v| v.is_finite()));
        }
    }
}
