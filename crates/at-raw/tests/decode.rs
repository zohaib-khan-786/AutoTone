//! Decode tests for the LibRaw backend (P0-7).
//!
//! Acceptance (docs/12 P0-7): the committed samples decode to scene-linear
//! Rec.2020 f32 with metadata, and the build-config test asserts the GPL
//! demosaic packs are disabled.
//!
//! Per-sample expectations (geometry, ISO, CFA, mean luminance) come from
//! `testdata/MANIFEST`, so a decoder or build-flag change that alters the
//! output fails here instead of silently changing pixels.

use std::path::{Path, PathBuf};

use at_raw::{DecodeOptions, LibRawBackend, OutputParams, RawBackend, RawError};
use at_types::{CfaPattern, ColorSpace, SourceKind};
use serde_json::Value;

fn testdata_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}

fn manifest() -> Value {
    let path = testdata_dir().join("MANIFEST");
    let text = std::fs::read_to_string(&path).expect("testdata/MANIFEST must be readable");
    serde_json::from_str(&text).expect("testdata/MANIFEST must be valid JSON")
}

fn decode(name: &str) -> at_raw::DecodedImage {
    LibRawBackend::new()
        .decode(&testdata_dir().join(name), DecodeOptions::default())
        .unwrap_or_else(|e| panic!("{name} failed to decode: {e}"))
}

fn assert_linear_rgb(image: &at_raw::DecodedImage) {
    assert_eq!(
        image.pixels.len(),
        image.sample_count(),
        "pixel buffer length must match the geometry"
    );
    assert!(image.width > 0 && image.height > 0);
    assert!(image.meta.is_valid(), "metadata must be plausible");
    assert_eq!(image.meta.source_kind, SourceKind::Raw);
    assert_eq!(image.meta.color_space, ColorSpace::Rec2020);
    assert_eq!(image.meta.bit_depth, 16);
    assert_eq!(
        image.meta.exposure_baseline_ev,
        Some(0.0),
        "no_auto_bright means LibRaw applied no exposure scale"
    );
    for (i, &v) in image.pixels.iter().enumerate() {
        assert!(v.is_finite(), "sample {i} is not finite");
        assert!(
            (0.0..=1.0).contains(&v),
            "sample {i} is outside [0, 1]: {v}"
        );
    }
    let nonzero = image.pixels.iter().any(|&v| v > 0.0);
    assert!(nonzero, "decoded image is entirely black");
}

fn mean_luma(image: &at_raw::DecodedImage) -> f64 {
    image.pixels.iter().map(|&v| f64::from(v)).sum::<f64>() / image.pixels.len() as f64
}

fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn cfa_from_manifest(name: &str) -> CfaPattern {
    match name {
        "RGGB" => CfaPattern::BayerRGGB,
        "GRBG" => CfaPattern::BayerGRBG,
        "GBRG" => CfaPattern::BayerGBRG,
        "BGGR" => CfaPattern::BayerBGGR,
        "XTRANS" => CfaPattern::XTrans,
        "MONO" => CfaPattern::Mono,
        // Demosaiced LinearRaw (lossy-JPEG DNG): LibRaw reports no CFA.
        "OTHER" => CfaPattern::Other,
        other => panic!("unknown CFA in MANIFEST: {other}"),
    }
}

/// Every manifest entry with an `expected` block is decoded and checked.
#[test]
fn decodes_every_manifest_sample_to_spec() {
    let manifest = manifest();
    let files = manifest["files"].as_array().expect("files array");
    let mut checked = 0;
    for file in files {
        let Some(expected) = file.get("expected") else {
            continue;
        };
        let rel = file["path"].as_str().expect("path");
        let rel = rel.strip_prefix("testdata/").unwrap_or(rel);
        let path = testdata_dir().join(rel);
        if !path.exists() {
            // The Samsung DNG lives in the external corpus (gitignored).
            eprintln!("skip {rel}: not fetched (run `just setup-corpus`)");
            continue;
        }

        let image = LibRawBackend::new()
            .decode(&path, DecodeOptions::default())
            .unwrap_or_else(|e| panic!("{rel} failed to decode: {e}"));
        assert_linear_rgb(&image);

        let width = expected["width"].as_u64().expect("expected.width") as u32;
        let height = expected["height"].as_u64().expect("expected.height") as u32;
        assert_eq!(
            (image.width, image.height),
            (width, height),
            "{rel}: geometry"
        );

        let iso = expected["iso"].as_u64().expect("expected.iso") as u32;
        assert_eq!(image.meta.iso, Some(iso), "{rel}: ISO");

        let camera = file["camera"].as_str().expect("camera");
        let decoded_camera = format!(
            "{} {}",
            image.meta.camera_make.as_deref().unwrap_or(""),
            image.meta.camera_model.as_deref().unwrap_or("")
        );
        assert_eq!(
            normalize(&decoded_camera),
            normalize(camera),
            "{rel}: make/model"
        );

        let cfa = expected["cfa"].as_str().expect("expected.cfa");
        assert_eq!(
            image.meta.cfa_pattern,
            Some(cfa_from_manifest(cfa)),
            "{rel}: CFA pattern"
        );

        let wb = image.meta.as_shot_wb.expect("as-shot WB must be present");
        assert!(
            wb.iter().all(|v| v.is_finite() && *v > 0.0),
            "{rel}: WB gains must be positive and finite, got {wb:?}"
        );
        assert!(
            (wb[1] - 1.0).abs() < 1e-6,
            "{rel}: green gain must be normalised to 1, got {wb:?}"
        );

        let range = expected["mean_luma_range"]
            .as_array()
            .expect("expected.mean_luma_range");
        let lo = range[0].as_f64().expect("range min");
        let hi = range[1].as_f64().expect("range max");
        let mean = mean_luma(&image);
        assert!(
            (lo..=hi).contains(&mean),
            "{rel}: mean linear luminance {mean:.4} outside [{lo}, {hi}]"
        );

        checked += 1;
    }
    assert!(
        checked >= 5,
        "expected at least the five committed RAW samples, checked {checked}"
    );
}

#[test]
fn libraw_params_match_docs_03_3_1() {
    // docs/03 §3.1: output_bps=16, output_color=8 (Rec.2020), gamm={1,1},
    // no_auto_bright=1, use_camera_wb=1, use_auto_wb=0, use_camera_matrix=1,
    // user_qual=11 (DHT), highlight=0, adjust_maximum_thr=0, fbdd_noiserd=0.
    let p: OutputParams = LibRawBackend::output_params();
    assert_eq!(p.output_bps, 16);
    assert_eq!(p.output_color, 8, "8 is Rec.2020 in LibRaw 0.22.3");
    assert_eq!((p.gamm0, p.gamm1), (1.0, 1.0), "linear gamma");
    assert_eq!(p.no_auto_bright, 1);
    assert_eq!(p.use_camera_wb, 1);
    assert_eq!(p.use_auto_wb, 0);
    assert_eq!(p.use_camera_matrix, 1);
    assert_eq!(p.user_qual, 11, "DHT");
    assert_eq!(p.highlight, 0);
    assert_eq!(p.adjust_maximum_thr, 0.0);
    assert_eq!(p.fbdd_noiserd, 0);
    assert_eq!(p.half_size, 0, "default decode is full size");
}

#[test]
fn half_size_is_quarter_of_the_pixels() {
    let full = decode("raw/google_pixel4xl.dng");
    let half = LibRawBackend::new()
        .decode(
            &testdata_dir().join("raw/google_pixel4xl.dng"),
            DecodeOptions { half_size: true },
        )
        .expect("half-size decode");
    // half_size halves each axis, so the pixel count is about one quarter.
    // LibRaw rounds each axis, so allow a couple of pixels of slack.
    let full_px = full.width as u64 * full.height as u64;
    let half_px = half.width as u64 * half.height as u64;
    assert!((i64::from(half.width) * 2 - i64::from(full.width)).abs() <= 2);
    assert!((i64::from(half.height) * 2 - i64::from(full.height)).abs() <= 2);
    let ratio = half_px as f64 / full_px as f64;
    assert!(
        (0.2..=0.3).contains(&ratio),
        "half-size pixel ratio is {ratio}"
    );
    assert_linear_rgb(&half);
}

#[test]
fn truncated_file_is_an_error_not_a_panic() {
    let err = LibRawBackend::new()
        .decode(
            &testdata_dir().join("raw/nikon_d2h_lossy12.truncated.nef"),
            DecodeOptions::default(),
        )
        .expect_err("truncated NEF must fail");
    assert!(matches!(
        err,
        RawError::Corrupt(_) | RawError::Unsupported(_) | RawError::TooLarge(_)
    ));
}

#[test]
fn bit_flipped_file_is_an_error_or_decodes_without_panicking() {
    // A single flipped bit may still decode (it lands in image data, not the
    // header); the requirement is only that nothing panics.
    let result = LibRawBackend::new().decode(
        &testdata_dir().join("raw/nikon_d2h_lossy12.bitflip.nef"),
        DecodeOptions::default(),
    );
    match result {
        Ok(image) => assert_linear_rgb(&image),
        Err(err) => assert!(matches!(
            err,
            RawError::Corrupt(_) | RawError::Unsupported(_) | RawError::TooLarge(_)
        )),
    }
}

#[test]
fn random_garbage_is_rejected() {
    let dir = std::env::temp_dir().join(format!("at-raw-garbage-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    // Both a RAW extension and a DNG extension, so the DNG path is covered too.
    for name in ["garbage.nef", "garbage.dng"] {
        let path = dir.join(name);
        std::fs::write(&path, vec![0xA5u8; 4096]).expect("write garbage");
        let result = LibRawBackend::new().decode(&path, DecodeOptions::default());
        std::fs::remove_file(&path).ok();
        assert!(result.is_err(), "{name} must not decode");
    }
    std::fs::remove_dir(&dir).ok();
}

#[test]
fn reports_the_pinned_libraw_version() {
    let version = LibRawBackend::version();
    assert!(
        version.starts_with("0.22.3"),
        "unexpected LibRaw version: {version}"
    );
}

#[test]
fn gpl_demosaic_packs_are_disabled() {
    // Build-config assertion (docs/12 P0-7): the shipped demosaic is DHT, which
    // lives in the CDDL/LGPL tree, and no GPL pack is compiled in.
    assert_eq!(LibRawBackend::gpl_demosaic_packs(), 0);
    assert_eq!(
        LibRawBackend::demosaic_quality(),
        11,
        "DHT must be requested from LibRaw"
    );
}

#[test]
fn optional_codecs_are_compiled_and_work() {
    // ADR 0002 option A: USE_ZLIB and USE_JPEG are on, backed by the vendored
    // zlib and libjpeg-turbo. The selftest exercises both libraries directly;
    // no CC0 lossy-JPEG or floating-point DNG is in the corpus to drive
    // LibRaw's own paths (documented in ADR 0002 and DEFERRED).
    assert_eq!(LibRawBackend::codec_features(), 0b11, "zlib + libjpeg");
    assert_eq!(
        LibRawBackend::codec_selftest(),
        0b11,
        "both codecs must actually round-trip data"
    );
}

#[test]
fn meta_layout_matches_the_c_header() {
    assert_eq!(
        LibRawBackend::meta_struct_size(),
        LibRawBackend::meta_rust_size(),
        "the repr(C) mirror drifted from at_libraw_shim.h"
    );
}
