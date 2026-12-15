# 0002 — JPEG and zlib support for LibRaw

Status: **accepted — option A** (approved by the human 2026-12-15, implemented in
P0-7b; libjpeg-turbo updated to 3.2.1 the same day after the version check)
Date: 2026-12-14 (proposed), 2026-12-15 (accepted, revised)

## Context

`docs/01` D2 says LibRaw is built with `USE_ZLIB` and `USE_JPEG`. Both were
off in the P0-7 build (ADR 0003 §5), which recorded the options and their costs
for the human to choose (CLAUDE.md §6b: a new dependency license is the human's
decision).

What the two options buy:

- `USE_ZLIB` — LibRaw can inflate **floating-point DNGs** (`fp_dng.cpp`).
- `USE_JPEG` — LibRaw can decode **lossy-JPEG-compressed DNGs** with libjpeg.
  Lossless-JPEG DNGs (Compression 7, SOF3) already decode with LibRaw's own
  decoder and work today: the committed Pixel 4 XL DNG proves it.

## Options (as proposed)

| # | Approach | License | Build effort | Notes |
|---|---|---|---|---|
| A | Vendor zlib (C only) + libjpeg-turbo C-only build through `cc` | zlib license; BSD-3 + IJG | M | Static, no external tooling, no assembler |
| B | `miniz` + libjpeg-turbo C-only | MIT; BSD-3 + IJG | S + M | Smaller, but needs a zlib API-compat shim |
| C | System libraries (vcpkg, distro packages) | varies | S | Breaks reproducible builds and the single-binary promise |
| D | Keep both off, return a typed error | none | none | Loses phone lossy DNGs and FP DNGs |
| E | libjpeg-turbo **with SIMD** | BSD-3 + IJG | L | Adds NASM to every dev/CI machine for no product benefit |

## Decision

**Option A.** Vendored, static, C only, no CMake and no assembler:

- **zlib 1.4** (`crates/vendored/zlib`, zlib license) — 15 C files. Released
  2026-11-04, the current stable release; it fixes CVE-2026-85091 and a dozen
  other memory-safety bugs that affect untrusted deflate input. 1.3.2 is
  affected, so 1.4 is the right pin for the `USE_ZLIB` (FP DNG) path.
  Sources: [zlib 1.4 release notes](https://github.com/madler/zlib/releases/tag/v1.4),
  [ChangeLog](https://zlib.net/ChangeLog.txt), [zlib.net](https://zlib.net/).
- **libjpeg-turbo 3.2.1** (`crates/vendored/libjpeg-turbo`, BSD-3 + IJG),
  C-only build. 3.2.1 (2026-10-27) is the current stable release and fixes
  [CVE-2026-75466](https://nvd.nist.gov/vuln/detail/CVE-2026-75466) (PNG loader
  division by zero) plus a buffer overrun in merged (non-fancy) upsampling when
  a cropping region leaves a component plane 1–2 samples wide — exactly the kind
  of input a lossy-JPEG DNG can contain. See the
  [3.2.1 release notes](https://github.com/libjpeg-turbo/libjpeg-turbo/releases/tag/3.2.1)
  and [ChangeLog](https://github.com/libjpeg-turbo/libjpeg-turbo/blob/3.2.1/ChangeLog.md).
  2.1.5.1 (2023-02-08) is the last 2.x release and no longer receives fixes;
  it was the first pin and was replaced for that reason. 3.x does need
  `src/wrapper/*`, but the upstream release tarball ships those files, so no
  CMake is required: `build.rs` compiles `src/*.c` plus all `src/wrapper/*.c`
  variants (the 8-bit library references the 12/16-bit initialisers from
  `jdmaster.c` at run time). `jconfig.h`, `jconfigint.h` are written by
  `build.rs`; the static `jversion.h` comes from upstream.

`crates/libraw-sys/build.rs` compiles both, defines `USE_JPEG` and `USE_ZLIB`
for LibRaw, and links `raw`, `jpeg`, `z`.

**Measured binary size:** release `autotone.exe` built by `cargo build
--release -p at-cli`, with the two defines and without them:
**1,898,496 bytes vs 1,511,936 bytes → +386,560 bytes (+377 KiB)**, measured
2026-12-15 on Windows x86_64 with libjpeg-turbo 3.2.1 (the earlier 2.1.5.1 pin
measured +224,768 bytes; the difference is the 12/16-bit wrapper code that
3.2.1's 8-bit library links). Well inside the 0.5–0.7 MB estimate.

## Sample coverage

Both codec paths now have a committed-spec sample, fetched by
`just setup-corpus` because of the 50 MB git budget (entries and pins in
`testdata/MANIFEST`):

- `testdata/corpus/float_bayer_rggb16.dng` — Panasonic DC-S5M2, 16-bit float
  Bayer RGGB, Compression 8 (deflate). Exercises `USE_ZLIB`.
- `testdata/corpus/lossy_jpeg_canon5d3.dng` — Canon EOS 5D Mark III, Compression
  34892 (lossy JPEG), 8-bit demosaiced LinearRaw. Exercises `USE_JPEG`.

Both are CC0 and are decoded by the manifest-pinned test when present.

As a build-time check that does not depend on the corpus, the linked codecs
are also proven directly:
`at_libraw_codec_features()` reports which codecs are compiled in, and
`at_libraw_codec_selftest()` inflates/deflates an embedded zlib stream and
decodes an embedded 633-byte baseline JPEG. The test
`optional_codecs_are_compiled_and_work` asserts both bits. A real sample for
each variant remains a corpus follow-up (DEFERRED).

## What this ADR required, and where it is met

1. `build.rs` defines `USE_ZLIB` / `USE_JPEG` and links the vendored
   libraries — done; demosaic whitelist and `LIBRAW_NODLL` unchanged.
2. A committed sample per newly supported variant — both are in
   `testdata/MANIFEST` as external-corpus entries (see "Sample coverage").
3. `THIRD_PARTY_NOTICES.md` regenerated and `deny.toml` green — done;
   both licenses are on the approved table (zlib license, BSD-3 + IJG).
4. ADR moved to accepted with the chosen option and measured size — this file.

## References

- ADR 0003 — LibRaw build and shim; §5 explains why both options were off.
- `crates/libraw-sys/shim/at_codec_selftest.cpp` — the linked-codec proof.
- `docs/DEFERRED.md` — outcome of the corpus search for lossy/FP DNG samples.
