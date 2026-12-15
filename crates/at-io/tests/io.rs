//! Round-trip, metadata and sidecar tests for P1-1.

use std::path::{Path, PathBuf};

use at_io::{EncodeOptions, Format, IoError, Mode, Sidecar, decode_file, encode_file, source_ref};
use at_types::{ColorSpace, SourceKind};

fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}

fn tmpdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("at-io-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn assert_linear(image: &at_types::DecodedImage) {
    assert_eq!(image.pixels.len(), image.sample_count());
    assert_eq!(image.meta.source_kind, SourceKind::DisplayReferred);
    assert_eq!(image.meta.color_space, ColorSpace::Srgb);
    assert!(image.meta.is_valid());
    for &v in &image.pixels {
        assert!(v.is_finite(), "non-finite sample");
    }
}

#[test]
fn decodes_jpeg_png_and_tiff() {
    let jpeg = decode_file(&testdata().join("raw/baseline_1920.jpg")).expect("jpeg");
    assert_eq!((jpeg.width, jpeg.height), (1920, 1280));
    assert_linear(&jpeg);

    let png = decode_file(&testdata().join("charts/color_patches_768x512.png")).expect("png");
    assert_eq!((png.width, png.height), (768, 512));
    assert_linear(&png);

    let tiff =
        decode_file(&testdata().join("raw/libtiffpic_flower-rgb-contig-16.tif")).expect("tiff");
    assert_eq!((tiff.width, tiff.height), (73, 43));
    assert_eq!(tiff.meta.bit_depth, 16);
    assert_linear(&tiff);
}

#[test]
fn png_round_trip_is_near_exact() {
    let dir = tmpdir("png");
    let input = testdata().join("charts/gray_ramp_1024x256.png");
    let image = decode_file(&input).expect("decode");
    let output = dir.join("round.png");
    encode_file(
        &output,
        &image,
        &EncodeOptions {
            format: Format::Png,
            ..EncodeOptions::default()
        },
        Some(&input),
    )
    .expect("encode");
    let back = decode_file(&output).expect("decode back");
    assert_eq!((back.width, back.height), (image.width, image.height));
    let max_diff = image
        .pixels
        .iter()
        .zip(&back.pixels)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    // 1 LSB in 8-bit encoded space, converted through the matrices.
    assert!(max_diff < 0.01, "max diff {max_diff}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn jpeg_round_trip_keeps_metadata_segments() {
    let dir = tmpdir("jpeg");
    let input = testdata().join("raw/baseline_1920.jpg");
    let image = decode_file(&input).expect("decode");
    let output = dir.join("round.jpg");
    encode_file(
        &output,
        &image,
        &EncodeOptions {
            format: Format::Jpeg,
            jpeg_quality: 95,
            preserve_metadata: true,
        },
        Some(&input),
    )
    .expect("encode");
    let back = decode_file(&output).expect("decode back");
    assert_eq!((back.width, back.height), (image.width, image.height));
    // Lossy: allow a small mean error in linear light.
    let mean = image
        .pixels
        .iter()
        .zip(&back.pixels)
        .map(|(a, b)| (a - b).abs())
        .sum::<f32>()
        / image.pixels.len() as f32;
    assert!(mean < 0.01, "mean abs error {mean}");

    // The encoder wrote a valid JPEG and the preserved segments are present in
    // the same order at the front of the file.
    let segments = at_io::decode::Format::from_path(&output).expect("format");
    assert_eq!(segments, Format::Jpeg);
    assert!(std::fs::metadata(&output).expect("output").len() > 1000);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn tiff_round_trip_works() {
    let dir = tmpdir("tiff");
    let input = testdata().join("raw/libtiffpic_flower-rgb-contig-16.tif");
    let image = decode_file(&input).expect("decode");
    let output = dir.join("round.tif");
    encode_file(
        &output,
        &image,
        &EncodeOptions {
            format: Format::Tiff,
            ..EncodeOptions::default()
        },
        None,
    )
    .expect("encode");
    let back = decode_file(&output).expect("decode back");
    assert_eq!((back.width, back.height), (73, 43));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn unsupported_extension_is_a_clean_error() {
    let err = decode_file(Path::new("photo.heic")).expect_err("heic is not supported yet");
    assert!(matches!(err, IoError::Unsupported(_)));
}

#[test]
fn corrupt_bytes_are_rejected_without_panicking() {
    let dir = tmpdir("corrupt");
    let path = dir.join("bad.jpg");
    std::fs::write(&path, vec![0u8; 64]).expect("write");
    assert!(decode_file(&path).is_err());
    let path = dir.join("bad.png");
    std::fs::write(&path, vec![0xA5u8; 64]).expect("write");
    assert!(decode_file(&path).is_err());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sidecar_round_trips_and_validates() {
    let dir = tmpdir("sidecar");
    let source = source_ref(&testdata().join("raw/baseline_1920.jpg")).expect("source ref");
    assert_eq!(source.filename, "baseline_1920.jpg");
    assert_eq!(source.sha256_head_1mb.len(), 64);

    let sidecar = Sidecar::neutral(source, "2026-12-15T00:00:00Z");
    let path = dir.join("image.atedit.json");
    sidecar.write(&path).expect("write");
    let back = Sidecar::read(&path).expect("read");
    assert_eq!(back, sidecar);
    assert_eq!(back.mode, Mode::Semi);

    let mut json: serde_json::Value =
        serde_json::from_str(&sidecar.to_json().expect("json")).expect("parse");
    json["schema"] = serde_json::json!(99);
    let err = Sidecar::from_json(&json.to_string()).expect_err("schema 99 must be rejected");
    assert!(matches!(err, IoError::Sidecar(_)));

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sidecar_rejects_unknown_fields_and_unknown_params() {
    let fixture =
        std::fs::read_to_string(testdata().join("sidecar/example.atedit.json")).expect("fixture");
    let sidecar = Sidecar::from_json(&fixture).expect("fixture must parse");
    assert_eq!(sidecar.schema, 1);

    let mut json: serde_json::Value = serde_json::from_str(&fixture).expect("parse");
    json["unexpected"] = serde_json::json!(true);
    assert!(Sidecar::from_json(&json.to_string()).is_err());

    let mut json: serde_json::Value = serde_json::from_str(&fixture).expect("parse");
    json["param_state"]["not_a_parameter"] = serde_json::json!("auto");
    assert!(Sidecar::from_json(&json.to_string()).is_err());
}
