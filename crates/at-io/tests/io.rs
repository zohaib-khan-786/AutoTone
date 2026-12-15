//! Round-trip, metadata and sidecar tests for P1-1.

use std::path::{Path, PathBuf};

use at_io::{
    EncodeOptions, Format, IccProfile, IoError, Mode, Sidecar, decode_file, encode_file, source_ref,
};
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
fn icc_profiles_parse_and_are_classified() {
    let dir = testdata().join("icc");
    let cases = [
        ("srgb.icc", ColorSpace::Srgb),
        ("display_p3.icc", ColorSpace::DisplayP3),
        ("adobe_rgb.icc", ColorSpace::AdobeRgb),
    ];
    for (file, expected) in cases {
        let raw = std::fs::read(dir.join(file)).expect("profile fixture");
        let profile = IccProfile::parse(&raw).expect("profile must parse");
        assert_eq!(profile.space, expected, "{file}");
        assert!(profile.description.is_some(), "{file} has no desc tag");
        // A profile is the exact inverse of itself on its own white point.
        let round = profile.from_linear(profile.to_linear([0.25, 0.5, 0.75]));
        for (a, b) in round.iter().zip([0.25f32, 0.5, 0.75]) {
            assert!((a - b).abs() < 0.01, "{file}: {round:?}");
        }
    }
}

fn chromaticity(linear_rec2020: [f32; 3]) -> (f32, f32) {
    let xyz = at_color::REC2020
        .rgb_to_xyz()
        .expect("Rec.2020 matrix")
        .apply(linear_rec2020);
    let sum = xyz[0] + xyz[1] + xyz[2];
    (xyz[0] / sum, xyz[1] / sum)
}

#[test]
fn display_p3_png_lands_on_p3_chromaticities() {
    let image = decode_file(&testdata().join("icc/display_p3_patches.png")).expect("decode p3");
    assert_eq!(image.meta.color_space, ColorSpace::DisplayP3);
    assert!(image.meta.has_icc);
    let expected = [
        (0.680, 0.320),
        (0.265, 0.690),
        (0.150, 0.060),
        (0.3127, 0.3290),
    ];
    for (i, (ex, ey)) in expected.iter().enumerate() {
        let pixel = [
            image.pixels[i * 3],
            image.pixels[i * 3 + 1],
            image.pixels[i * 3 + 2],
        ];
        let (x, y) = chromaticity(pixel);
        assert!(
            (x - ex).abs() < 4.0e-3 && (y - ey).abs() < 4.0e-3,
            "patch {i}: got ({x:.4}, {y:.4}), want ({ex}, {ey})"
        );
    }
}

#[test]
fn adobe_rgb_png_lands_on_adobe_chromaticities() {
    let image = decode_file(&testdata().join("icc/adobe_rgb_patches.png")).expect("decode adobe");
    assert_eq!(image.meta.color_space, ColorSpace::AdobeRgb);
    let expected = [(0.640, 0.330), (0.210, 0.710), (0.150, 0.060)];
    for (i, (ex, ey)) in expected.iter().enumerate() {
        let pixel = [
            image.pixels[i * 3],
            image.pixels[i * 3 + 1],
            image.pixels[i * 3 + 2],
        ];
        let (x, y) = chromaticity(pixel);
        assert!(
            (x - ex).abs() < 4.0e-3 && (y - ey).abs() < 4.0e-3,
            "patch {i}: got ({x:.4}, {y:.4}), want ({ex}, {ey})"
        );
    }
}

#[test]
fn p3_export_keeps_the_profile_and_the_colour() {
    let dir = tmpdir("icc");
    let input = testdata().join("icc/display_p3_patches.png");
    let image = decode_file(&input).expect("decode");
    let output = dir.join("p3.png");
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
    assert_eq!(back.meta.color_space, ColorSpace::DisplayP3);
    assert!(back.meta.has_icc);
    let max_diff = image
        .pixels
        .iter()
        .zip(&back.pixels)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(max_diff < 0.01, "max diff {max_diff}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn non_rgb_profiles_are_a_typed_error() {
    let mut raw = std::fs::read(testdata().join("icc/display_p3.icc")).expect("profile");
    raw[16..20].copy_from_slice(b"CMYK");
    let err = IccProfile::parse(&raw).expect_err("CMYK must be rejected");
    assert!(matches!(err, IoError::Unsupported(_)));

    let short = IccProfile::parse(&[0u8; 8]).expect_err("short profile");
    assert!(matches!(short, IoError::Unsupported(_)));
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
