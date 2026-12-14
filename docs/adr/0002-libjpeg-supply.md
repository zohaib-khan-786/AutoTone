# 0002 — JPEG and zlib support for LibRaw

Status: **proposed — awaiting human approval** (not implemented in P0-7)
Date: 2026-12-14

## Context

`docs/01` D2 says LibRaw is built with `USE_ZLIB` and `USE_JPEG`. Both are
**off** in the P0-7 build (ADR 0003 §5). This ADR records the options and their
costs so the human can choose; the agent does not decide a license or a new
vendored dependency alone (CLAUDE.md §6b).

What the two options actually buy:

- `USE_ZLIB` — LibRaw can inflate **floating-point DNGs** (`fp_dng.cpp`,
  "ZLIB support (FP dng)" in upstream `Makefile.dist`). Rare, but produced by
  some scientific and phone pipelines.
- `USE_JPEG` — LibRaw can decode **lossy-JPEG-compressed DNGs**, the DNG
  variant from some phones, using libjpeg. Lossless-JPEG DNGs (Compression 7
  with SOF3) are decoded by LibRaw's **own** lossless decoder and work today:
  the committed Pixel 4 XL DNG proves it.

Evidence from this build: all six RAW samples (NEF, CR3, ARW, X-Trans RAF,
Pixel DNG and the external Samsung DNG) decode with both options off. No file
in `testdata/` exercises either option, so **nothing in the current corpus
proves the clean-error path for a lossy DNG**; the closest proof is the
garbage-DNG test (`random_garbage_is_rejected` uses a `.dng` file) and the
truncated-NEF test. A partially patched Pixel DNG (first SOF3 marker → SOF0)
still decodes in LibRaw 0.22.3, so it is not a valid counter-example either.

**Deadline:** resolve before Phase 0 exits. Either the options are enabled with
a real lossy/FP DNG sample in the corpus, or the roadmap and docs/01 D2 are
amended to say the project does not support those DNG variants and the decoder
returns a typed error for them.

## Options

| # | Approach | License | Build effort | Added binary size (estimate) | Notes |
|---|---|---|---|---|---|
| A | Vendor zlib 1.3.x (≈ 12 C files, no assembly) + libjpeg-turbo C-only build (`WITH_SIMD=0`, ≈ 120 C files) through `cc` | zlib (zlib license, permissive); libjpeg-turbo BSD-3 + IJG | **M** | ≈ +0.5–0.7 MB per binary, measured at the first integration | Both are well-understood, static, no external tooling. C-only avoids NASM, at some speed cost that does not matter for occasional DNG decode. |
| B | Vendor `miniz` (MIT, zlib-compatible API) for zlib + libjpeg-turbo C-only for JPEG | MIT; BSD-3 + IJG | **S + M** | ≈ +0.4–0.6 MB | `miniz` is far smaller than zlib but needs an API-compat shim (`miniz` vs `zlib.h` symbols) checked against `fp_dng.cpp`. |
| C | Use system/native libraries (vcpkg, distro packages) | depends on the system (zlib, IJG/BSD) | **S** | dynamic, varies | Breaks reproducible builds and the single-binary promise; not acceptable for shippable Windows/Android artifacts without pinning every platform. |
| D | Keep both off; return a typed error for lossy/FP DNG | none added | **none** | 0 | Requires amending docs/01 D2 and docs/03 §3.1, and documenting the unsupported variants. Loses some phone DNGs and FP DNGs. |
| E | Vendor libjpeg-turbo **with SIMD** | BSD-3 + IJG | **L** (NASM on Windows, per-platform asm) | slightly larger | Fastest JPEG path, but adds an assembler toolchain to every dev/CI machine for no product benefit at our volumes. |

## Recommendation (for approval, not a decision)

**A**, with a real lossy-JPEG DNG and one FP DNG added to the corpus in the same
change, so the acceptance test proves the path rather than asserting a flag.
If corpus size is the concern, **B** for zlib only, and JPEG still deferred.

## What the approved option must deliver

1. `build.rs` defines `USE_ZLIB` / `USE_JPEG` and links the vendored libraries;
   the Demosaic whitelist and `LIBRAW_NODLL` behaviour are unchanged.
2. A committed sample per newly supported variant (or a documented exception),
   and a decode test pinning its manifest facts like the other samples.
3. `THIRD_PARTY_NOTICES.md` regenerated and `deny.toml` still green.
4. This ADR moves to `accepted` with the chosen option and measured binary size.

## References

- ADR 0003 — LibRaw build and shim; §5 explains why both options are off.
- `docs/DEFERRED.md` — the `DEFERRED(P0-7)` row with the same deadline.
- CLAUDE.md §6b — a new dependency license needs the human's approval.
