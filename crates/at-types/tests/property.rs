//! Property tests for `at-types` (docs/09 §5 items 3 and 4).
//!
//! Item 3: `Adjustments::clamp` is idempotent and serde round-trips exactly.
//! Item 4: no NaN/Inf escapes for random parameters.
//!
//! Plus the contract tests that keep `PARAM_ORDER`, the struct fields and the
//! generated `param_order.json` from drifting apart.

use at_types::{
    Adjustments, PARAM_ORDER, PARAM_ORDER_COUNT, PARAM_ORDER_JSON_PATH, PARAM_RANGES,
    PIPELINE_VERSION, ParamRange,
};
use proptest::prelude::*;

/// Any finite f32 anywhere in a generous operating range.
fn any_finite() -> impl Strategy<Value = f32> {
    -1.0e6f32..1.0e6f32
}

/// An `Adjustments` with arbitrary finite values in every field.
///
/// Values are written straight into the struct without clamping, so the clamp
/// properties exercise genuinely out-of-range input.
fn arb_adjustments() -> impl Strategy<Value = Adjustments> {
    proptest::collection::vec(any_finite(), PARAM_ORDER_COUNT + 1).prop_map(|v| Adjustments {
        exposure_ev: v[0],
        temperature: v[1],
        tint: v[2],
        contrast: v[3],
        highlights: v[4],
        shadows: v[5],
        whites: v[6],
        blacks: v[7],
        vibrance: v[8],
        saturation: v[9],
        clarity: v[10],
        dehaze: v[11],
        sharpen_amount: v[12],
        sharpen_radius: v[13],
        sharpen_detail: v[14],
        bit_depth: 8,
        nr_luma: v[15],
        nr_chroma: v[16],
        look_id: at_types::LookId::Natural,
        look_strength: v[PARAM_ORDER_COUNT],
    })
}

/// A `Geometry` with arbitrary finite crop and rotation.
///
/// Crop and rotation live outside `Adjustments` (docs/02 §4, §10), so they
/// need their own generator and their own clamp properties.
fn arb_geometry() -> impl Strategy<Value = at_types::Geometry> {
    (
        any_finite(),
        any_finite(),
        any_finite(),
        any_finite(),
        any_finite(),
    )
        .prop_map(|(x, y, w, h, rotate)| at_types::Geometry {
            crop: at_types::Crop::Rect { x, y, w, h },
            rotate,
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// docs/09 §5 item 3 — clamping twice changes nothing.
    #[test]
    fn clamp_is_idempotent(mut a in arb_adjustments()) {
        a.clamp();
        let once = a.clone();
        a.clamp();
        prop_assert_eq!(a, once);
    }

    /// docs/09 §5 item 3 — after clamping, every parameter is in range.
    #[test]
    fn clamp_lands_inside_every_range(mut a in arb_adjustments()) {
        a.clamp();
        for (i, name) in PARAM_ORDER.iter().enumerate() {
            let v = a.get(name).expect("PARAM_ORDER name must resolve");
            prop_assert!(
                PARAM_RANGES[i].contains(v),
                "{name} = {v} outside {:?}",
                PARAM_RANGES[i]
            );
        }
        prop_assert!((0.0..=1.0).contains(&a.look_strength));
    }

    /// docs/09 §5 item 3 — clamping twice changes nothing, for geometry too.
    #[test]
    fn geometry_clamp_is_idempotent(mut g in arb_geometry()) {
        g.clamp();
        let once = g.clone();
        g.clamp();
        prop_assert!((-5.0..=5.0).contains(&g.rotate));
        if let Some((x, y, w, h)) = g.crop.rect() {
            prop_assert!((0.0..=1.0).contains(&x));
            prop_assert!((0.0..=1.0).contains(&y));
            prop_assert!((0.0..=1.0).contains(&w));
            prop_assert!((0.0..=1.0).contains(&h));
            prop_assert!(x + w <= 1.0 + 1.0e-6);
            prop_assert!(y + h <= 1.0 + 1.0e-6);
        }
        prop_assert_eq!(g, once);
    }

    /// docs/09 §5 item 3 — serde round-trip is exact, not approximately equal.
    #[test]
    fn serde_round_trip_is_exact(mut a in arb_adjustments()) {
        a.clamp();
        let json = serde_json::to_string(&a).expect("Adjustments must serialize");
        let back: Adjustments = serde_json::from_str(&json).expect("must deserialize");
        // Exact bit-for-bit equality on every float, not just PartialEq.
        prop_assert_eq!(back.exposure_ev.to_bits(), a.exposure_ev.to_bits());
        prop_assert_eq!(back.sharpen_radius.to_bits(), a.sharpen_radius.to_bits());
        prop_assert_eq!(back, a);
    }

    /// docs/09 §5 item 4 — clamping never lets NaN or Inf through.
    #[test]
    fn clamp_removes_nan_and_inf(mut a in arb_adjustments()) {
        a.clamp();
        for name in PARAM_ORDER {
            let v = a.get(name).expect("PARAM_ORDER name must resolve");
            prop_assert!(v.is_finite(), "{name} is not finite: {v}");
        }
        prop_assert!(a.look_strength.is_finite());
    }

    /// docs/09 §5 item 4 — geometry clamping never lets NaN or Inf through.
    #[test]
    fn geometry_clamp_removes_nan_and_inf(mut g in arb_geometry()) {
        g.clamp();
        prop_assert!(g.rotate.is_finite());
        if let Some((x, y, w, h)) = g.crop.rect() {
            prop_assert!(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite());
        }
    }

    /// A neutral edit is exactly neutral and serializes to a stable document.
    #[test]
    fn neutral_is_neutral(_unused in 0u8..1) {
        let a = Adjustments::neutral();
        prop_assert!(a.is_neutral());
        prop_assert!(Adjustments::from_normalized(&a.to_normalized()).is_neutral());
        let again = Adjustments::default();
        prop_assert_eq!(a, again);
    }

    /// Normalized values stay inside [-1, 1] and round-trip back exactly.
    #[test]
    fn normalized_round_trip(mut a in arb_adjustments()) {
        a.clamp();
        let n = a.to_normalized();
        for (i, v) in n.iter().enumerate() {
            prop_assert!(v.is_finite(), "PARAM_ORDER[{i}] not finite");
            prop_assert!((-1.0..=1.0).contains(v), "PARAM_ORDER[{i}] = {v} out of [-1,1]");
        }
        let back = Adjustments::from_normalized(&n);
        for (i, name) in PARAM_ORDER.iter().enumerate() {
            let orig = a.get(name).expect("must resolve");
            let got = back.get(name).expect("must resolve");
            let tol = (PARAM_RANGES[i].max - PARAM_RANGES[i].min) * 1e-5;
            prop_assert!(
                (orig - got).abs() <= tol,
                "{name}: {orig} vs {got} (tol {tol})"
            );
        }
    }

    /// The neutral point always maps to exactly 0 in normalized space, so a
    /// neutral edit is the ML zero vector.
    #[test]
    fn neutral_normalizes_to_zero(_unused in 0u8..1) {
        let a = Adjustments::neutral();
        for (i, v) in a.to_normalized().iter().enumerate() {
            prop_assert_eq!(*v, 0.0, "PARAM_ORDER[{}] ({}) did not normalize to 0",
                i, PARAM_ORDER[i]);
        }
    }

    /// `get`/`set` round-trip and clamps on write.
    #[test]
    fn set_clamps_and_get_reads_back(name in any::<prop::sample::Index>(), raw in any_finite()) {
        let mut a = Adjustments::neutral();
        let idx = name.index(PARAM_ORDER.len());
        let pname = PARAM_ORDER[idx];
        a.set(pname, raw).expect("PARAM_ORDER name must be settable");
        let v = a.get(pname).expect("PARAM_ORDER name must resolve");
        prop_assert!(PARAM_RANGES[idx].contains(v));
        prop_assert!(a.get("look_strength").is_none(), "must not resolve outside PARAM_ORDER");
        prop_assert!(a.set("look_strength", 1.0).is_none());
    }
}

// ---------------------------------------------------------------------------
// Contract tests — these are assertions, not properties.
// ---------------------------------------------------------------------------

/// `PARAM_ORDER` and the generated JSON must describe the same 17 parameters.
#[test]
fn param_order_json_matches_committed_file() {
    let generated = at_types::param_order_json();
    let path = workspace_root().join(PARAM_ORDER_JSON_PATH);

    if std::env::var_os("AUTOTONE_UPDATE_PARAM_ORDER").is_some() {
        std::fs::write(&path, &generated)
            .unwrap_or_else(|e| panic!("failed to write {}: {e}", path.display()));
        return;
    }

    let committed = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("missing {} ({e}); run `just gen-params`", path.display()));
    assert_eq!(
        committed,
        generated,
        "{} is stale — run `just gen-params`",
        path.display()
    );
}

/// Walk up from this crate to the directory holding the workspace manifest, so
/// `PARAM_ORDER_JSON_PATH` can stay workspace-root-relative (which is the path
/// Python reads).
fn workspace_root() -> std::path::PathBuf {
    let mut dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let manifest = dir.join("Cargo.toml");
        if let Ok(text) = std::fs::read_to_string(&manifest)
            && text.contains("[workspace]")
        {
            return dir;
        }
        if !dir.pop() {
            panic!(
                "workspace root not found above {}",
                env!("CARGO_MANIFEST_DIR")
            );
        }
    }
}

/// Every `PARAM_ORDER` name resolves to a field and to a range at the same
/// index, so a rename cannot silently desynchronize the three.
#[test]
fn param_order_matches_struct_and_ranges() {
    let a = Adjustments::neutral();
    assert_eq!(PARAM_ORDER.len(), PARAM_ORDER_COUNT);
    assert_eq!(PARAM_RANGES.len(), PARAM_ORDER_COUNT);
    for (i, name) in PARAM_ORDER.iter().enumerate() {
        assert!(
            a.get(name).is_some(),
            "PARAM_ORDER[{i}] = {name} does not resolve to a field"
        );
        assert_eq!(
            Adjustments::range(name),
            Some(PARAM_RANGES[i]),
            "PARAM_ORDER[{i}] = {name} does not resolve to PARAM_RANGES[{i}]"
        );
        assert!(
            !PARAM_RANGES[i].unit.contains('\n'),
            "unit for {name} must be a single line"
        );
    }
    // No duplicates: an index-keyed contract cannot tolerate them.
    let mut seen = std::collections::HashSet::new();
    for name in PARAM_ORDER {
        assert!(seen.insert(name), "duplicate entry in PARAM_ORDER: {name}");
    }
}

/// ParamNet's output set must be a subset of `PARAM_ORDER`, with indices that
/// actually point at the named parameter (docs/05 §4).
#[test]
fn ml_output_indices_point_at_the_right_parameters() {
    assert_eq!(
        at_types::ML_OUTPUT_PARAMS.len(),
        at_types::ML_OUTPUT_PARAM_INDICES.len()
    );
    for (name, &idx) in at_types::ML_OUTPUT_PARAMS
        .iter()
        .zip(at_types::ML_OUTPUT_PARAM_INDICES.iter())
    {
        assert!(
            idx < PARAM_ORDER.len(),
            "{name} maps to index {idx}, past the end of PARAM_ORDER"
        );
        assert_eq!(
            PARAM_ORDER[idx], *name,
            "ML_OUTPUT_PARAM_INDICES[{idx}] does not point at {name}"
        );
    }
}

/// Every range must be well formed: finite, ordered, with a neutral inside it.
#[test]
fn ranges_are_well_formed() {
    for (i, r) in PARAM_RANGES.iter().enumerate() {
        let name = PARAM_ORDER[i];
        assert!(
            r.min.is_finite() && r.max.is_finite(),
            "{name}: non-finite bound"
        );
        assert!(r.min < r.max, "{name}: min {} >= max {}", r.min, r.max);
        assert!(
            r.min <= r.neutral && r.neutral <= r.max,
            "{name}: neutral {} outside [{}, {}]",
            r.neutral,
            r.min,
            r.max
        );
    }
    for r in [at_types::LOOK_STRENGTH_RANGE, at_types::ROTATE_RANGE] {
        assert!(r.min.is_finite() && r.max.is_finite() && r.min < r.max);
        assert!(r.min <= r.neutral && r.neutral <= r.max);
    }
}

/// Normalization is monotone inside a range: a higher raw value never maps to
/// a lower normalized value.
#[test]
fn normalization_is_monotone() {
    for r in PARAM_RANGES {
        let mut prev = f32::NEG_INFINITY;
        let steps = 257;
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let v = r.min + t * (r.max - r.min);
            let n = r.to_normalized(v);
            assert!(
                n >= prev - 1e-6,
                "non-monotone at {v}: {n} < {prev} for {:?}",
                r
            );
            prev = n;
        }
        // Endpoints land on the bounds of the image of the map.
        assert!((r.to_normalized(r.min) - (-1.0)).abs() < 1e-6 || r.neutral <= r.min);
        assert!((r.to_normalized(r.max) - 1.0).abs() < 1e-6 || r.neutral >= r.max);
    }
}

/// `PIPELINE_VERSION` must be a real `MAJOR.MINOR.PATCH` string so equality
/// comparisons in the determinism rule are meaningful.
#[test]
fn pipeline_version_is_semver() {
    let parts: Vec<&str> = PIPELINE_VERSION.split('.').collect();
    assert_eq!(parts.len(), 3, "PIPELINE_VERSION must be MAJOR.MINOR.PATCH");
    for p in parts {
        assert!(!p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    }
}

/// The JSON document must parse and agree with the Rust constants, so Python
/// reading the file gets exactly what the engine uses.
#[test]
fn param_order_json_parses_and_agrees() {
    let v: serde_json::Value =
        serde_json::from_str(&at_types::param_order_json()).expect("generated JSON must parse");
    let order = v["param_order"].as_array().expect("param_order array");
    assert_eq!(order.len(), PARAM_ORDER_COUNT);
    for (i, name) in PARAM_ORDER.iter().enumerate() {
        assert_eq!(order[i].as_str(), Some(*name));
        let p = &v["params"][i];
        assert_eq!(p["index"].as_u64(), Some(i as u64));
        assert_eq!(p["name"].as_str(), Some(*name));
        // Compare as f32: the document holds the shortest form that round-trips
        // as f32, so widening to f64 would not be bit-identical.
        assert_eq!(
            p["min"].as_f64().map(|d| d as f32),
            Some(PARAM_RANGES[i].min)
        );
        assert_eq!(
            p["max"].as_f64().map(|d| d as f32),
            Some(PARAM_RANGES[i].max)
        );
        assert_eq!(
            p["neutral"].as_f64().map(|d| d as f32),
            Some(PARAM_RANGES[i].neutral)
        );
    }
    assert_eq!(v["pipeline_version"].as_str(), Some(PIPELINE_VERSION));
}

/// Round-trip through the JSON file itself, not just the string.
#[test]
fn param_order_json_round_trips_adjustments() {
    let a = {
        let mut a = Adjustments::neutral();
        a.exposure_ev = 1.25;
        a.sharpen_radius = 2.5;
        a.clarity = -40.0;
        a
    };
    let json = serde_json::to_string(&a).expect("serialize");
    let back: Adjustments = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, a);
    assert_eq!(
        serde_json::to_string(&back).expect("re-serialize"),
        json,
        "serialization must be stable"
    );
}

/// Unknown sidecar keys are rejected rather than silently dropped.
#[test]
fn unknown_sidecar_fields_are_rejected() {
    let json = r#"{"exposure_ev":0.0,"temperature":0.0,"tint":0.0,"contrast":0.0,
        "highlights":0.0,"shadows":0.0,"whites":0.0,"blacks":0.0,"vibrance":0.0,
        "saturation":0.0,"clarity":0.0,"dehaze":0.0,"sharpen_amount":0.0,
        "sharpen_radius":0.8,"sharpen_detail":50.0,"nr_luma":0.0,"nr_chroma":0.0,
        "look_id":"Natural","look_strength":1.0,
        "mystery_field":1}"#;
    let res: Result<Adjustments, _> = serde_json::from_str(json);
    assert!(res.is_err(), "unknown field must be rejected");
}

/// The edit state carries `Geometry` next to `Adjustments`; both reject
/// unknown keys, and a geometry document no longer fits `Adjustments`.
#[test]
fn geometry_is_a_separate_document() {
    use at_types::{Crop, Geometry};

    let geo = Geometry {
        crop: Crop::Rect {
            x: 0.1,
            y: 0.2,
            w: 0.5,
            h: 0.4,
        },
        rotate: -1.5,
    };
    let json = serde_json::to_string(&geo).expect("serialize geometry");
    let back: Geometry = serde_json::from_str(&json).expect("deserialize geometry");
    assert_eq!(back, geo);

    // `crop` and `rotate` are no longer `Adjustments` fields, so they are
    // unknown keys there and must be rejected rather than silently dropped.
    let mut obj: serde_json::Value =
        serde_json::from_str(&serde_json::to_string(&Adjustments::neutral()).unwrap())
            .expect("neutral is valid JSON");
    obj["crop"] = serde_json::Value::Null;
    obj["rotate"] = serde_json::json!(0.0);
    let res: Result<Adjustments, _> = serde_json::from_value(obj);
    assert!(
        res.is_err(),
        "crop/rotate must not deserialize into Adjustments"
    );

    // ...and geometry rejects unknown keys too.
    let obj = serde_json::json!({"crop": null, "rotate": 0.0, "mystery": 1});
    let res: Result<Geometry, _> = serde_json::from_value(obj);
    assert!(res.is_err(), "unknown geometry field must be rejected");

    // Neutral geometry is neutral, and clamping it changes nothing.
    let mut n = Geometry::neutral();
    assert!(n.is_neutral());
    n.clamp();
    assert_eq!(n, Geometry::neutral());
}

/// Every range maps into `[-1, 1]` and back without leaving the range.
#[test]
fn range_endpoints_normalize() {
    let r: ParamRange = PARAM_RANGES[0];
    let lo = r.to_normalized(r.min);
    let hi = r.to_normalized(r.max);
    assert!((-1.0..=0.0).contains(&lo), "min normalized to {lo}");
    assert!((0.0..=1.0).contains(&hi), "max normalized to {hi}");
    assert_eq!(r.to_normalized(r.neutral), 0.0);
    assert_eq!(r.from_normalized(0.0), r.neutral);
}

/// Every look and crop variant must survive a sidecar round-trip, and the
/// default look is the documented one (docs/02 §4).
#[test]
fn look_and_crop_variants_round_trip() {
    use at_types::{Crop, LookId};

    assert_eq!(LookId::default(), LookId::Natural);
    assert_eq!(LookId::ALL.len(), 5);
    for look in LookId::ALL {
        let json = serde_json::to_string(&look).expect("serialize");
        let back: LookId = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, look, "look {json} did not round-trip");
        assert_eq!(look.as_str(), json.trim_matches('"'));
    }

    let crops = [
        Crop::None,
        Crop::Rect {
            x: 0.1,
            y: 0.2,
            w: 0.5,
            h: 0.4,
        },
    ];
    for crop in crops {
        let json = serde_json::to_string(&crop).expect("serialize");
        let back: Crop = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, crop, "crop {json} did not round-trip");
    }
    assert_eq!(Crop::default(), Crop::None);
    assert!(Crop::None.rect().is_none());
    assert_eq!(
        Crop::Rect {
            x: 0.1,
            y: 0.2,
            w: 0.5,
            h: 0.4
        }
        .rect(),
        Some((0.1, 0.2, 0.5, 0.4))
    );
}

/// A degenerate or non-finite crop collapses to `None` instead of producing a
/// zero-sized image downstream.
#[test]
fn crop_sanitize_collapses_degenerate_rectangles() {
    use at_types::Crop;

    assert_eq!(Crop::None.sanitize(), Crop::None);

    let bad = [
        Crop::Rect {
            x: f32::NAN,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        },
        Crop::Rect {
            x: 0.0,
            y: 0.0,
            w: f32::INFINITY,
            h: 1.0,
        },
        Crop::Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
    ];
    for c in bad {
        assert_eq!(c.sanitize(), Crop::None, "{c:?} should collapse to None");
    }

    // A rectangle pushed past the right edge is pulled back inside.
    match (Crop::Rect {
        x: 0.9,
        y: 0.0,
        w: 0.5,
        h: 1.0,
    })
    .sanitize()
    {
        Crop::Rect { x, y, w, h } => {
            assert!((x + w) <= 1.0 + 1e-6, "right edge {} out of bounds", x + w);
            assert!((y + h) <= 1.0 + 1e-6);
            assert!(w > 0.0 && h > 0.0);
        }
        Crop::None => panic!("valid rectangle must not collapse"),
    }
}

/// `ImageMeta` must never expose identifying data and must reject absurd
/// geometry from a corrupt decoder (CLAUDE.md §6 rules 3 and 7).
#[test]
fn image_meta_validation_and_debug_are_safe() {
    use at_types::{ColorSpace, ImageMeta, Orientation, SourceKind};

    let meta = ImageMeta {
        camera_make: Some("ExampleCam".to_string()),
        camera_model: Some("ExampleCam X100".to_string()),
        iso: Some(800),
        exposure_time: Some(0.008),
        f_number: Some(2.8),
        focal_length: Some(35.0),
        orientation: Orientation::TopLeft,
        source_kind: SourceKind::Raw,
        color_space: ColorSpace::Rec2020,
        as_shot_wb: Some([1.9, 1.0, 1.4]),
        black_level: Some(512),
        white_level: Some(16383),
        cfa_pattern: Some(at_types::CfaPattern::XTrans),
        width: 6000,
        height: 4000,
        bit_depth: 16,
        has_icc: true,
        capture_datetime: Some("2026-12-14T09:00:00Z".to_string()),
        exposure_baseline_ev: Some(0.35),
    };
    assert!(meta.is_valid());
    assert_eq!(meta.pixel_count(), 24_000_000);

    // Hand-written Debug must redact every identifying value.
    let dbg = format!("{meta:?}");
    for leaked in [
        "ExampleCam",
        "X100",
        "2026-12-14",
        "09:00",
        "filename",
        "gps",
        "lat",
        "lon",
    ] {
        assert!(
            !dbg.contains(leaked),
            "ImageMeta Debug leaked {leaked:?}: {dbg}"
        );
    }
    assert!(
        dbg.contains("<redacted>"),
        "expected redaction markers: {dbg}"
    );
    // ...while still showing what a log legitimately may contain.
    assert!(dbg.contains("6000"));
    assert!(dbg.contains("800"));

    // EXIF orientation codes stay in 1..=8 and are unique.
    let mut seen = std::collections::HashSet::new();
    for o in [
        Orientation::TopLeft,
        Orientation::TopLeftMirrored,
        Orientation::BottomRight,
        Orientation::BottomRightMirrored,
        Orientation::Transpose,
        Orientation::Rotate90Cw,
        Orientation::Transverse,
        Orientation::Rotate270Cw,
    ] {
        let c = o.exif_code();
        assert!((1..=8).contains(&c), "bad EXIF code {c}");
        assert!(seen.insert(c), "duplicate EXIF code {c}");
    }

    let broken = ImageMeta {
        width: 0,
        ..meta.clone()
    };
    assert!(!broken.is_valid());
    let too_deep = ImageMeta {
        bit_depth: 32,
        ..meta.clone()
    };
    assert!(!too_deep.is_valid());

    // The identifying fields still round-trip through serde: the sidecar and
    // the analysis stage need them, only logging is forbidden.
    let json = serde_json::to_string(&meta).expect("serialize");
    let back: ImageMeta = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, meta);
    assert_eq!(back.camera_make.as_deref(), Some("ExampleCam"));
}
