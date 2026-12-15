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

/// `JPEG_SOURCES` from libjpeg-turbo 2.1.5.1's `CMakeLists.txt`: the 8-bit
/// library with arithmetic coding, no SIMD (no NASM on any build machine).
const JPEG_SOURCES: &[&str] = &[
    "jcapimin.c",
    "jcapistd.c",
    "jccoefct.c",
    "jccolor.c",
    "jcdctmgr.c",
    "jchuff.c",
    "jcicc.c",
    "jcinit.c",
    "jcmainct.c",
    "jcmarker.c",
    "jcmaster.c",
    "jcomapi.c",
    "jcparam.c",
    "jcphuff.c",
    "jcprepct.c",
    "jcsample.c",
    "jctrans.c",
    "jdapimin.c",
    "jdapistd.c",
    "jdatadst.c",
    "jdatasrc.c",
    "jdcoefct.c",
    "jdcolor.c",
    "jddctmgr.c",
    "jdhuff.c",
    "jdicc.c",
    "jdinput.c",
    "jdmainct.c",
    "jdmarker.c",
    "jdmaster.c",
    "jdmerge.c",
    "jdphuff.c",
    "jdpostct.c",
    "jdsample.c",
    "jdtrans.c",
    "jerror.c",
    "jfdctflt.c",
    "jfdctfst.c",
    "jfdctint.c",
    "jidctflt.c",
    "jidctfst.c",
    "jidctint.c",
    "jidctred.c",
    "jquant1.c",
    "jquant2.c",
    "jutils.c",
    "jmemmgr.c",
    "jmemnobs.c",
    "jaricom.c",
    "jcarith.c",
    "jdarith.c",
    // The no-SIMD stub SIMD object (CMake's `simd` target when WITH_SIMD=0).
    // jccolext/jdcolext/jstdhuff/... are #included by the files above and must
    // not be compiled as separate translation units.
    "jsimd_none.c",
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

/// Write the two generated libjpeg-turbo headers into `OUT_DIR`.
///
/// Upstream generates them with CMake (`@VAR@` / `#cmakedefine`); we do not run
/// CMake, so this writes the same values for an 8-bit, no-SIMD, arithmetic-
/// enabled build. `JPEG_LIB_VERSION 62` is the libjpeg v6.2 ABI that LibRaw
/// expects when `USE_JPEG8` is not defined.
fn write_jpeg_config(out_dir: &Path) {
    let is_windows = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let is_msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let pointer_bits = env::var("CARGO_CFG_TARGET_POINTER_WIDTH").unwrap_or_else(|_| "64".into());

    let windows_block = if is_windows {
        "\n#ifndef __RPCNDR_H__\ntypedef unsigned char boolean;\n#endif\n#define HAVE_BOOLEAN\n#if !(defined(_BASETSD_H_) || defined(_BASETSD_H))\ntypedef short INT16;\ntypedef signed int INT32;\n#endif\n#define XMD_H\n"
    } else {
        ""
    };
    let jconfig = format!(
        "/* generated by crates/libraw-sys/build.rs for libjpeg-turbo 2.1.5.1 */\n\
#define JPEG_LIB_VERSION 62\n\
#define LIBJPEG_TURBO_VERSION \"2.1.5.1\"\n\
#define LIBJPEG_TURBO_VERSION_NUMBER 2001051\n\
#define C_ARITH_CODING_SUPPORTED 1\n\
#define D_ARITH_CODING_SUPPORTED 1\n\
#define MEM_SRCDST_SUPPORTED 1\n\
#define BITS_IN_JSAMPLE 8\n{windows_block}"
    );

    let (inline_kw, thread_kw) = if is_msvc {
        ("__forceinline", "__declspec(thread)")
    } else {
        ("inline", "__thread")
    };
    let jconfigint = format!(
        "/* generated by crates/libraw-sys/build.rs for libjpeg-turbo 2.1.5.1 */\n\
#define BUILD \"autotone\"\n\
#define INLINE {inline_kw}\n\
#define THREAD_LOCAL {thread_kw}\n\
#define PACKAGE_NAME \"libjpeg-turbo\"\n\
#define VERSION \"2.1.5.1\"\n\
#define SIZEOF_SIZE_T {size_of_size_t}\n\
#define FALLTHROUGH\n",
        size_of_size_t = if pointer_bits == "32" { 4 } else { 8 }
    );

    fs::write(out_dir.join("jconfig.h"), jconfig).expect("write jconfig.h");
    fs::write(out_dir.join("jconfigint.h"), jconfigint).expect("write jconfigint.h");
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let libraw = manifest_dir.join("../vendored/libraw");
    let src = libraw.join("src");
    let shim = manifest_dir.join("shim");
    let zlib = manifest_dir.join("../vendored/zlib");
    let jpeg = manifest_dir.join("../vendored/libjpeg-turbo");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    println!("cargo:rerun-if-changed={}", shim.display());
    println!("cargo:rerun-if-changed={}", libraw.join("libraw").display());
    println!("cargo:rerun-if-changed={}", src.display());
    println!("cargo:rerun-if-changed={}", zlib.display());
    println!("cargo:rerun-if-changed={}", jpeg.display());

    check_demosaic_whitelist(&src.join("demosaic"));

    // Vendored zlib (zlib license) and libjpeg-turbo 2.1.5.1 (BSD-3 + IJG),
    // both static, both C only. ADR 0002 option A.
    let zlib_sources: Vec<PathBuf> = [
        "adler32.c",
        "compress.c",
        "crc32.c",
        "deflate.c",
        "gzclose.c",
        "gzlib.c",
        "gzread.c",
        "gzwrite.c",
        "infback.c",
        "inffast.c",
        "inflate.c",
        "inftrees.c",
        "trees.c",
        "uncompr.c",
        "zutil.c",
    ]
    .iter()
    .map(|name| zlib.join(name))
    .collect();
    for path in &zlib_sources {
        assert!(path.is_file(), "missing zlib source {}", path.display());
    }
    cc::Build::new()
        .warnings(false)
        .include(&zlib)
        .files(&zlib_sources)
        .compile("z");

    write_jpeg_config(&out_dir);
    let jpeg_sources: Vec<PathBuf> = JPEG_SOURCES.iter().map(|name| jpeg.join(name)).collect();
    for path in &jpeg_sources {
        assert!(
            path.is_file(),
            "missing libjpeg-turbo source {}",
            path.display()
        );
    }
    let mut jpeg_build = cc::Build::new();
    jpeg_build
        .warnings(false)
        .include(&out_dir)
        .include(&jpeg)
        .define("JPEG_LIB_VERSION", "62")
        .files(&jpeg_sources);
    // libjpeg-turbo needs this for its inline helper files.
    jpeg_build.flag_if_supported("/EHsc");
    jpeg_build.compile("jpeg");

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
        .define("USE_JPEG", None)
        .define("USE_ZLIB", None)
        .include(&out_dir)
        .include(&jpeg)
        .include(&zlib)
        // MSVC needs exceptions enabled for the C++ standard library paths
        // LibRaw uses; the flag is ignored by non-MSVC compilers.
        .flag_if_supported("/EHsc")
        .files(&sources)
        .file(shim.join("at_libraw_shim.cpp"))
        .file(shim.join("at_codec_selftest.cpp"));

    build.compile("raw");

    // Order matters for static archives: LibRaw refers to jpeg/zlib symbols.
    println!("cargo:rustc-link-lib=static=raw");
    println!("cargo:rustc-link-lib=static=jpeg");
    println!("cargo:rustc-link-lib=static=z");
}
