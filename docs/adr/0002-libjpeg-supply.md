# 0002 — JPEG and zlib support for LibRaw

Status: **accepted — option A** (approved by the human 2026-12-15, implemented in P0-7b)
Date: 2026-12-14 (proposed), 2026-12-15 (accepted)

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

- **zlib 1.4** (`crates/vendored/zlib`, zlib license) — 15 C files.
- **libjpeg-turbo 2.1.5.1** (`crates/vendored/libjpeg-turbo`, BSD-3 + IJG),
  C-only build. The 2.x line is the last C-only release with the `src/*.c`
  layout: 3.x needs CMake-generated `src/wrapper/*` sources, which option A
  rules out. `jconfig.h`, `jconfigint.h` are written by `build.rs`; the static
  `jversion.h` comes from upstream.

`crates/libraw-sys/build.rs` compiles both, defines `USE_JPEG` and `USE_ZLIB`
for LibRaw, and links `raw`, `jpeg`, `z`.

**Measured binary size:** release `autotone.exe` built by `cargo build
--release -p at-cli`, with the two defines and without them:
**1,736,704 bytes vs 1,511,936 bytes → +224,768 bytes (+219 KiB)**, measured
2026-12-15 on Windows x86_64. Well inside the 0.5–0.7 MB estimate.

## Sample-gap exception

The corpus has **no lossy-JPEG DNG and no floating-point DNG**. A CC0 file of
either kind was not found, and fabricating one would not prove the path. Both
CR3 (whose RAW is lossless-JPEG inside the container) and the lossless Pixel
DNG are decoded by LibRaw's own decoder, so they do not exercise these flags.

Instead of an unproven flag, the build proves that the linked codecs work:
`at_libraw_codec_features()` reports which codecs are compiled in, and
`at_libraw_codec_selftest()` inflates/deflates an embedded zlib stream and
decodes an embedded 633-byte baseline JPEG. The test
`optional_codecs_are_compiled_and_work` asserts both bits. A real sample for
each variant remains a corpus follow-up (DEFERRED).

## What this ADR required, and where it is met

1. `build.rs` defines `USE_ZLIB` / `USE_JPEG` and links the vendored
   libraries — done; demosaic whitelist and `LIBRAW_NODLL` unchanged.
2. A committed sample per newly supported variant, or a documented exception —
   exception documented above.
3. `THIRD_PARTY_NOTICES.md` regenerated and `deny.toml` green — done;
   both licenses are on the approved table (zlib license, BSD-3 + IJG).
4. ADR moved to accepted with the chosen option and measured size — this file.

## References

- ADR 0003 — LibRaw build and shim; §5 explains why both options were off.
- `crates/libraw-sys/shim/at_codec_selftest.cpp` — the linked-codec proof.
- `docs/DEFERRED.md` — corpus follow-up for lossy/FP DNG samples.
