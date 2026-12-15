//! Visual ICC check (docs/03 §3.2, ADR 0004).
//!
//! Writes, for each wide-gamut fixture, three PNGs to the git-ignored
//! `testdata/previews/icc/` folder:
//!
//! - `<name>_original.png`  — the fixture as committed (tagged profile),
//! - `<name>_roundtrip.png` — decoded to linear Rec.2020 and encoded back into
//!   the same profile, so it must look identical to the original,
//! - `<name>_as_srgb.png`   — decoded and encoded as untagged sRGB, which shows
//!   the gamut conversion (out-of-sRGB colours clip).
//!
//! Run: `cargo run -p at-io --example icc_check`

use std::path::PathBuf;

use at_io::{EncodeOptions, Format, decode_file, encode_file};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixtures = root.join("testdata/icc");
    let out = root.join("testdata/previews/icc");
    std::fs::create_dir_all(&out)?;

    for name in ["display_p3", "adobe_rgb"] {
        let input = fixtures.join(format!("{name}_gradient.png"));
        let image = decode_file(&input)?;
        let stem = out.join(name);

        std::fs::copy(&input, stem.with_file_name(format!("{name}_original.png")))?;

        let roundtrip = stem.with_file_name(format!("{name}_roundtrip.png"));
        encode_file(
            &roundtrip,
            &image,
            &EncodeOptions {
                format: Format::Png,
                ..EncodeOptions::default()
            },
            Some(&input),
        )?;

        let as_srgb = stem.with_file_name(format!("{name}_as_srgb.png"));
        encode_file(
            &as_srgb,
            &image,
            &EncodeOptions {
                format: Format::Png,
                preserve_metadata: false,
                ..EncodeOptions::default()
            },
            None,
        )?;

        let back = decode_file(&roundtrip)?;
        let max_diff = image
            .pixels
            .iter()
            .zip(&back.pixels)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        println!(
            "{name}: {}x{}, space {:?}, round-trip max diff {max_diff:.5}",
            image.width, image.height, image.meta.color_space
        );
    }

    println!("output: {}", out.display());
    Ok(())
}
