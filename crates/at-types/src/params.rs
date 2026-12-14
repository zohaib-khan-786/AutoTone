//! The single fixed parameter order shared with Python.
//!
//! `PARAM_ORDER` is the contract between the Rust engine and the ML side
//! (docs/02 §4): `Adjustments::to_normalized()` emits values in exactly this
//! order, and the Python reference implementation reads the same list out of
//! the generated [`param_order_json`] / `param_order.json`. Never reorder or
//! rename an entry without bumping the ML model `MAJOR` version in the same
//! change (docs/05 §10).
//!
//! The set was fixed by decision on 2026-12-14 (see
//! `docs/adr/0001-parameter-order.md`): **every continuous slider scalar** in
//! `Adjustments`, i.e. all 17 of them. Look, crop and rotate are excluded
//! because they are not continuous ML targets.

/// Every continuous slider scalar in [`crate::Adjustments`], in fixed order.
///
/// Index `i` here is index `i` in `Adjustments::to_normalized()` and index `i`
/// in `PARAM_RANGES`.
pub const PARAM_ORDER: [&str; 17] = [
    "exposure_ev",
    "temperature",
    "tint",
    "contrast",
    "highlights",
    "shadows",
    "whites",
    "blacks",
    "vibrance",
    "saturation",
    "clarity",
    "dehaze",
    "sharpen_amount",
    "sharpen_radius",
    "sharpen_detail",
    "nr_luma",
    "nr_chroma",
];

/// Number of entries in [`PARAM_ORDER`] — the width of the normalized vector.
pub const PARAM_ORDER_COUNT: usize = PARAM_ORDER.len();

/// The parameters ParamNet v1 predicts (docs/05 §4), listed by name.
///
/// The corresponding indices into [`PARAM_ORDER`] are [`ML_OUTPUT_PARAM_INDICES`].
/// Everything else in `PARAM_ORDER` is either solved by the classical rules
/// (docs/04) or supplied by the user.
///
/// Sharpen and noise parameters are deliberately absent: the differentiable
/// renderer does not cover them, so ParamNet only applies a small residual to
/// the rule-based values (docs/05 §4).
pub const ML_OUTPUT_PARAMS: [&str; 10] = [
    "exposure_ev",
    "temperature",
    "tint",
    "contrast",
    "highlights",
    "shadows",
    "whites",
    "blacks",
    "vibrance",
    "saturation",
];

/// [`ML_OUTPUT_PARAMS`] expressed as indices into [`PARAM_ORDER`], in the same
/// order as `ML_OUTPUT_PARAMS`. Exported to the model manifest so Python can
/// slice the engine's parameter vector without hardcoding positions.
pub const ML_OUTPUT_PARAM_INDICES: [usize; ML_OUTPUT_PARAMS.len()] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];

/// Path of the generated JSON file, relative to the workspace root.
///
/// Both languages read this one file (docs/02 §4); it is produced from the Rust
/// constants by `just gen-params` and verified by a test, so Rust stays the
/// single source of truth.
pub const PARAM_ORDER_JSON_PATH: &str = "crates/at-types/param_order.json";

/// Build the JSON document that both Rust and Python consume.
///
/// Regenerate the committed file with `just gen-params`; the test
/// `param_order_json_matches_committed_file` fails if they drift apart.
pub fn param_order_json() -> String {
    let ranges = crate::adjustments::PARAM_RANGES;
    let params: Vec<String> = PARAM_ORDER
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let r = ranges[i];
            format!(
                "    {{\"index\": {i}, \"name\": \"{name}\", \"min\": {}, \"max\": {}, \
                 \"neutral\": {}, \"unit\": \"{}\", \"description\": \"{}\"}}",
                json_f32(r.min),
                json_f32(r.max),
                json_f32(r.neutral),
                r.unit,
                escape(r.description),
            )
        })
        .collect();

    let other: [(crate::adjustments::ParamRange, &str, &str); 2] = [
        (
            crate::adjustments::LOOK_STRENGTH_RANGE,
            "look_strength",
            "adjustments",
        ),
        (crate::geometry::ROTATE_RANGE, "rotate", "geometry"),
    ];
    let other_json: Vec<String> = other
        .iter()
        .map(|(r, name, parent)| {
            format!(
                "    {{\"name\": \"{name}\", \"parent\": \"{parent}\", \"min\": {}, \"max\": {}, \
                 \"neutral\": {}, \"unit\": \"{}\", \"description\": \"{}\"}}",
                json_f32(r.min),
                json_f32(r.max),
                json_f32(r.neutral),
                r.unit,
                escape(r.description),
            )
        })
        .collect();

    let order_json: Vec<String> = PARAM_ORDER.iter().map(|n| format!("\"{n}\"")).collect();
    let ml_names: Vec<String> = ML_OUTPUT_PARAMS
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect();
    let ml_idx: Vec<String> = ML_OUTPUT_PARAM_INDICES
        .iter()
        .map(|i| i.to_string())
        .collect();

    format!(
        "{{\n  \"pipeline_version\": \"{}\",\n  \"param_order\": [{}],\n  \"params\": [\n{}\n  ],\n  \
         \"ml_output\": {{\n    \"names\": [{}],\n    \"indices\": [{}]\n  }},\n  \"ranges_outside_param_order\": [\n{}\n  ]\n}}\n",
        crate::pipeline::PIPELINE_VERSION,
        order_json.join(", "),
        params.join(",\n"),
        ml_names.join(", "),
        ml_idx.join(", "),
        other_json.join(",\n"),
    )
}

/// Format an `f32` the way `serde_json` would, so the hand-built document and
/// a parsed-and-rewritten one agree byte for byte.
fn json_f32(v: f32) -> String {
    serde_json::to_string(&v).unwrap_or_else(|_| "0.0".to_string())
}

fn escape(s: &str) -> String {
    serde_json::to_string(s)
        .map(|q| q[1..q.len() - 1].to_string())
        .unwrap_or_else(|_| s.to_string())
}
