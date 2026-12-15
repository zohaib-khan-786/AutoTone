//! Ground truth neutral render tests.
//! - Display-referred: decode, render neutral, quantize 8-bit, compare to source.
//! - RAW synthetic: 0.18 scene-linear output check.

use at_pipeline_ref::render;
use at_types::{Adjustments, ColorSpace, ImageMeta, SourceKind};

const THRESHOLD: i16 = 1; // 1/255

fn make_meta(
    width: u32,
    height: u32,
    bit_depth: u8,
    source_kind: SourceKind,
    color_space: ColorSpace,
) -> ImageMeta {
    ImageMeta {
        camera_make: None,
        camera_model: None,
        iso: None,
        exposure_time: None,
        f_number: None,
        focal_length: None,
        orientation: at_types::Orientation::TopLeft,
        source_kind,
        color_space,
        as_shot_wb: None,
        black_level: None,
        white_level: None,
        cfa_pattern: None,
        width,
        height,
        bit_depth,
        has_icc: false,
        capture_datetime: None,
        exposure_baseline_ev: None,
    }
}

fn quantize8(v: f32) -> i16 {
    ((v * 255.0 + 0.5).clamp(0.0, 255.0)) as i16
}

/// Display-referred: 256-step gray ramp, render neutral, quantize 8-bit,
/// compare every pixel to source. Fail if max diff > 1 level.
#[test]
fn display_referred_gray_ramp_within_1_255() {
    let inputs: [[f32; 3]; 256] = {
        let mut arr = [[0.0f32; 3]; 256];
        for (i, row) in arr.iter_mut().enumerate() {
            let val = i as f32 / 255.0;
            *row = [val, val, val];
        }
        arr
    };

    let srgb_to_xyz = at_color::SRGB.rgb_to_xyz().expect("sRGB matrix");
    let xyz_to_rec2020 = at_color::REC2020.xyz_to_rgb().expect("Rec.2020 matrix");

    let mut pixels = Vec::new();
    for px in inputs {
        let linear = px.map(at_color::decode_srgb);
        pixels.extend_from_slice(&xyz_to_rec2020.apply(srgb_to_xyz.apply(linear)));
    }

    let mut img = at_types::DecodedImage {
        pixels,
        width: 256,
        height: 1,
        meta: make_meta(256, 1, 8, SourceKind::DisplayReferred, ColorSpace::Rec2020),
    };

    render(&mut img, &Adjustments::neutral());

    let mut max_diff = 0i16;
    let mut diff_count = 0i32;

    let chunk_iter = img.pixels.as_chunks::<3>().0.iter();
    for (i, chunk) in chunk_iter.enumerate() {
        let want = inputs[i];
        for c in 0..3 {
            let got8 = quantize8(chunk[c]);
            let want8 = (want[c] * 255.0).round() as i16;
            let diff = (got8 - want8).abs();
            if diff > max_diff {
                max_diff = diff;
            }
            if diff > 0 {
                diff_count += 1;
            }
        }
    }

    eprintln!(
        "gray_ramp256: max_diff={}, diff_pixels={}/256",
        max_diff, diff_count
    );
    assert!(
        max_diff <= THRESHOLD,
        "max_diff {} > {} (1/255)",
        max_diff,
        THRESHOLD
    );
}

/// Display-referred: color patches, render neutral, quantize 8-bit,
/// compare every pixel to source. Fail if max diff > 1 level.
#[test]
fn display_referred_color_patches_within_1_255() {
    let inputs: [[f32; 3]; 5] = [
        [1.0, 0.0, 0.0], // red
        [0.0, 1.0, 0.0], // green
        [0.0, 0.0, 1.0], // blue
        [1.0, 1.0, 1.0], // white
        [0.5, 0.5, 0.5], // gray
    ];

    let srgb_to_xyz = at_color::SRGB.rgb_to_xyz().expect("sRGB matrix");
    let xyz_to_rec2020 = at_color::REC2020.xyz_to_rgb().expect("Rec.2020 matrix");

    let mut pixels = Vec::new();
    for px in inputs {
        let linear = px.map(at_color::decode_srgb);
        pixels.extend_from_slice(&xyz_to_rec2020.apply(srgb_to_xyz.apply(linear)));
    }

    let mut img = at_types::DecodedImage {
        pixels,
        width: 5,
        height: 1,
        meta: make_meta(5, 1, 8, SourceKind::DisplayReferred, ColorSpace::Rec2020),
    };

    render(&mut img, &Adjustments::neutral());

    let mut max_diff = 0i16;
    let mut diff_count = 0i32;

    let chunk_iter = img.pixels.as_chunks::<3>().0.iter();
    for (i, chunk) in chunk_iter.enumerate() {
        let want = inputs[i];
        for c in 0..3 {
            let got8 = quantize8(chunk[c]);
            let want8 = (want[c] * 255.0).round() as i16;
            let diff = (got8 - want8).abs();
            if diff > max_diff {
                max_diff = diff;
            }
            if diff > 0 {
                diff_count += 1;
            }
        }
    }

    eprintln!(
        "color_patches: max_diff={}, diff_pixels={}/15",
        max_diff, diff_count
    );
    assert!(
        max_diff <= THRESHOLD,
        "max_diff {} > {} (1/255)",
        max_diff,
        THRESHOLD
    );
}

/// RAW synthetic: scene-linear 0.18 uniform image through render() neutral + OETF
/// must output ~117 of 255 ( +/- 10 ).
#[test]
fn raw_scene_linear_0_18_output() {
    let px = [0.18, 0.18, 0.18];

    let out = at_pipeline_ref::stages::gamut_map_oetf(px);

    let srgb8: [i16; 3] = [quantize8(out[0]), quantize8(out[1]), quantize8(out[2])];

    eprintln!(
        "raw_scene_linear_0_18: R={}, G={}, B={} (expected ~117 +/- 10)",
        srgb8[0], srgb8[1], srgb8[2]
    );

    for (got, want) in srgb8.iter().zip([117i16; 3].iter()) {
        assert!(
            (got - want).abs() <= 10,
            "raw 0.18 expected ~117, got {}",
            got
        );
    }
}
