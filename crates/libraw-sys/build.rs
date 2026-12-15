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

/// `JPEG_SOURCES`: the precision-independent part of the libjpeg-turbo 3.2.1
/// library, 8-bit build, arithmetic coding on, no SIMD (no NASM on any build
/// machine). 3.x splits per-precision code into `src/wrapper/*.c`; only the
/// `-8` variants are compiled here and the wrapper directory is on the include
/// path. `jccolext.c`, `jdcolext.c`, `jdcol565.c`, `jdmrgext.c` and
/// `jdmrg565.c` are `#include`d by their callers and must not be compiled.
const JPEG_SOURCES: &[&str] = &[
    "jcapimin.c",
    "jcicc.c",
    "jcinit.c",
    "jcmarker.c",
    "jcmaster.c",
    "jcomapi.c",
    "jctrans.c",
    "jdapimin.c",
    "jdatadst.c",
    "jdatasrc.c",
    "jdicc.c",
    "jdinput.c",
    "jdmarker.c",
    "jdmaster.c",
    "jdtrans.c",
    "jerror.c",
    "jfdctflt.c",
    "jmemmgr.c",
    "jmemnobs.c",
    "jaricom.c",
    "jcarith.c",
    "jdarith.c",
    "jdhuff.c",
    "jcphuff.c",
    "jdphuff.c",
    "jclhuff.c",
    "jdlhuff.c",
    // Huffman bit-count table: MSVC has no __builtin_ctzl, so the table is
    // compiled in rather than computed with an intrinsic.
    "jpeg_nbits.c",
];

/// libjpeg-turbo 3.2.1's per-precision wrappers: `src/wrapper/<name>-{8,12,16}.c`
/// each `#include` the shared implementation with `BITS_IN_JSAMPLE` set. The
/// 8-bit library still references the 12/16-bit initialisers from `jdmaster.c`
/// (they are selected at run time), so all three variants must be compiled.
fn jpeg_wrapper_sources(jpeg: &Path) -> Vec<PathBuf> {
    let dir = jpeg.join("wrapper");
    let mut sources: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .map(|entry| entry.expect("read wrapper entry").path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("c"))
        .collect();
    sources.sort();
    for path in &sources {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            name.ends_with("-8.c") || name.ends_with("-12.c") || name.ends_with("-16.c"),
            "unexpected file in libjpeg-turbo wrapper dir: {name}"
        );
    }
    assert!(
        sources.len() >= 60,
        "libjpeg-turbo wrapper dir looks incomplete ({} files)",
        sources.len()
    );
    sources
}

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
/// expects when `USE_JPEG8` is not defined. 3.2.1's `src/wrapper/*` and
/// `jpeg_nbits.c` need `HIDDEN` and `HAVE_INTRIN_H` as well.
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
        "/* generated by crates/libraw-sys/build.rs for libjpeg-turbo 3.2.1 */\n\
#define JPEG_LIB_VERSION 62\n\
#define LIBJPEG_TURBO_VERSION \"3.2.1\"\n\
#define LIBJPEG_TURBO_VERSION_NUMBER 3002001\n\
#define C_ARITH_CODING_SUPPORTED 1\n\
#define D_ARITH_CODING_SUPPORTED 1\n\
#define MEM_SRCDST_SUPPORTED 1\n\
#ifndef BITS_IN_JSAMPLE\n\
#define BITS_IN_JSAMPLE 8\n\
#endif\n{windows_block}"
    );

    let (inline_kw, thread_kw) = if is_msvc {
        ("__forceinline", "__declspec(thread)")
    } else {
        ("inline", "__thread")
    };
    let jconfigint = format!(
        "/* generated by crates/libraw-sys/build.rs for libjpeg-turbo 3.2.1 */\n\
#define BUILD \"autotone\"\n\
#define HIDDEN\n\
#define INLINE {inline_kw}\n\
#define THREAD_LOCAL {thread_kw}\n\
#define PACKAGE_NAME \"libjpeg-turbo\"\n\
#define VERSION \"3.2.1\"\n\
#define SIZEOF_SIZE_T {size_of_size_t}\n\
{intrin}#define FALLTHROUGH\n",
        size_of_size_t = if pointer_bits == "32" { 4 } else { 8 },
        intrin = if is_msvc {
            "#define HAVE_INTRIN_H\n"
        } else {
            ""
        }
    );

    fs::write(out_dir.join("jconfig.h"), jconfig).expect("write jconfig.h");
    fs::write(out_dir.join("jconfigint.h"), jconfigint).expect("write jconfigint.h");
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let libraw = manifest_dir.join("../vendored/libraw");
    let src = libraw.join("src");
    assert!(
        src.is_dir(),
        "LibRaw sources are missing at {}. It is a pinned submodule (ADR 0003): \
         run `git submodule update --init --recursive`.",
        src.display()
    );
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
    let mut jpeg_sources: Vec<PathBuf> = JPEG_SOURCES.iter().map(|name| jpeg.join(name)).collect();
    jpeg_sources.extend(jpeg_wrapper_sources(&jpeg));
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
