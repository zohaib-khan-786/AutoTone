//! Build and link the pinned LibRaw submodule plus our narrow C shim (P0-7).
//!
//! Decisions (docs/adr/0003):
//! - LibRaw is compiled from `crates/vendored/libraw` at tag `0.22.3`, pinned
//!   by the submodule commit recorded in the superproject.
//! - Only sources inside that tree are compiled, and the list is explicit:
//!   LibRaw ships `*_ph.cpp` placeholder files that redefine the same symbols
//!   as the real implementations, so globbing the directory breaks the link.
//!   The list below is `Makefile.am`'s `lib_libraw_a_SOURCES` for 0.22.3.
//! - `src/demosaic` is checked against a whitelist, so a GPL demosaic pack
//!   added to the tree fails the build instead of shipping silently
//!   (CLAUDE.md §6 rule 1).
//! - No bindgen: the shim exposes a small C surface (ADR 0003).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// `lib_libraw_a_SOURCES` from the vendored `Makefile.am`, minus
/// `libraw_c_api.cpp` (we call the C++ class through the shim instead of the
/// parallel C API, which would duplicate symbols).
const LIBRAW_SOURCES: &[&str] = &[
    "src/libraw_datastream.cpp",
    "src/decoders/canon_600.cpp",
    "src/decoders/crx.cpp",
    "src/decoders/pana8.cpp",
    "src/decoders/decoders_dcraw.cpp",
    "src/decoders/sonycc.cpp",
    "src/decoders/decoders_libraw_dcrdefs.cpp",
    "src/decoders/olympus14.cpp",
    "src/decoders/decoders_libraw.cpp",
    "src/decoders/dng.cpp",
    "src/decoders/fp_dng.cpp",
    "src/decoders/fuji_compressed.cpp",
    "src/decoders/generic.cpp",
    "src/decoders/kodak_decoders.cpp",
    "src/decoders/load_mfbacks.cpp",
    "src/decoders/smal.cpp",
    "src/decoders/unpack_thumb.cpp",
    "src/decoders/unpack.cpp",
    "src/decompressors/losslessjpeg.cpp",
    "src/demosaic/aahd_demosaic.cpp",
    "src/demosaic/ahd_demosaic.cpp",
    "src/demosaic/dcb_demosaic.cpp",
    "src/demosaic/dht_demosaic.cpp",
    "src/demosaic/misc_demosaic.cpp",
    "src/demosaic/xtrans_demosaic.cpp",
    "src/integration/dngsdk_glue.cpp",
    "src/integration/rawspeed_glue.cpp",
    "src/metadata/adobepano.cpp",
    "src/metadata/canon.cpp",
    "src/metadata/ciff.cpp",
    "src/metadata/cr3_parser.cpp",
    "src/metadata/epson.cpp",
    "src/metadata/exif_gps.cpp",
    "src/metadata/fuji.cpp",
    "src/metadata/identify_tools.cpp",
    "src/metadata/identify.cpp",
    "src/metadata/kodak.cpp",
    "src/metadata/leica.cpp",
    "src/metadata/makernotes.cpp",
    "src/metadata/mediumformat.cpp",
    "src/metadata/minolta.cpp",
    "src/metadata/misc_parsers.cpp",
    "src/metadata/nikon.cpp",
    "src/metadata/normalize_model.cpp",
    "src/metadata/olympus.cpp",
    "src/metadata/hasselblad_model.cpp",
    "src/metadata/p1.cpp",
    "src/metadata/pentax.cpp",
    "src/metadata/samsung.cpp",
    "src/metadata/sony.cpp",
    "src/metadata/tiff.cpp",
    "src/postprocessing/aspect_ratio.cpp",
    "src/postprocessing/dcraw_process.cpp",
    "src/postprocessing/mem_image.cpp",
    "src/postprocessing/postprocessing_aux.cpp",
    "src/postprocessing/postprocessing_utils_dcrdefs.cpp",
    "src/postprocessing/postprocessing_utils.cpp",
    "src/preprocessing/ext_preprocess.cpp",
    "src/preprocessing/raw2image.cpp",
    "src/preprocessing/subtract_black.cpp",
    "src/tables/cameralist.cpp",
    "src/tables/colorconst.cpp",
    "src/tables/colordata.cpp",
    "src/tables/wblists.cpp",
    "src/utils/curves.cpp",
    "src/utils/decoder_info.cpp",
    "src/utils/init_close_utils.cpp",
    "src/utils/open.cpp",
    "src/utils/phaseone_processing.cpp",
    "src/utils/read_utils.cpp",
    "src/utils/thumb_utils.cpp",
    "src/utils/utils_dcraw.cpp",
    "src/utils/utils_libraw.cpp",
    "src/write/apply_profile.cpp",
    "src/write/file_write.cpp",
    "src/write/tiff_writer.cpp",
    "src/x3f/x3f_parse_process.cpp",
    "src/x3f/x3f_utils_patched.cpp",
];

/// Demosaic implementations that are part of LibRaw 0.22.3 and CDDL-licensed.
/// The optional GPL packs (AMaZE, LMMSE, ...) are separate downloads and must
/// never appear here.
const ALLOWED_DEMOSAIC_SOURCES: &[&str] = &[
    "aahd_demosaic.cpp",
    "ahd_demosaic.cpp",
    "dcb_demosaic.cpp",
    "dht_demosaic.cpp",
    "misc_demosaic.cpp",
    "xtrans_demosaic.cpp",
];

fn check_demosaic_whitelist(demosaic_dir: &Path) {
    let entries = fs::read_dir(demosaic_dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", demosaic_dir.display()));
    for entry in entries {
        let entry = entry.unwrap_or_else(|e| panic!("cannot read {}: {e}", demosaic_dir.display()));
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            ALLOWED_DEMOSAIC_SOURCES.contains(&name),
            "unexpected file in src/demosaic: {name}. GPL demosaic packs must not \
             be added to the vendored tree (CLAUDE.md §6 rule 1, docs/01 D2). \
             Update the whitelist in build.rs only after a license review."
        );
    }
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let libraw = manifest_dir.join("../vendored/libraw");
    let src = libraw.join("src");
    let shim = manifest_dir.join("shim");

    println!("cargo:rerun-if-changed={}", shim.display());
    println!("cargo:rerun-if-changed={}", libraw.join("libraw").display());
    println!("cargo:rerun-if-changed={}", src.display());

    check_demosaic_whitelist(&src.join("demosaic"));

    let sources: Vec<PathBuf> = LIBRAW_SOURCES
        .iter()
        .map(|rel| {
            let path = libraw.join(rel);
            assert!(
                path.is_file(),
                "missing LibRaw source {rel}; is the submodule at the pinned tag? \
                 Run `git submodule update --init`."
            );
            path
        })
        .collect();

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .warnings(false)
        .include(&libraw)
        .include(&src)
        // Static build: on Windows LibRaw otherwise marks the public C API as
        // dllimport and refuses to define its data members (C2491).
        .define("LIBRAW_NODLL", None)
        // MSVC needs exceptions enabled for the C++ standard library paths
        // LibRaw uses; the flag is ignored by non-MSVC compilers.
        .flag_if_supported("/EHsc")
        .files(&sources)
        .file(shim.join("at_libraw_shim.cpp"));

    // OpenMP and the optional JPEG/zlib support stay off for now. Both need a
    // native library we have not vendored yet (DEFERRED(P0-7) in
    // docs/DEFERRED.md); no file in the committed corpus needs them.
    build.compile("raw");

    println!("cargo:rustc-link-lib=static=raw");
}
