# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- **P0-5 follow-ups (human review, 2026-12-14):**
  - `crop` and `rotate` moved out of `Adjustments` into a new `Geometry`
    struct that the edit state carries alongside it. The sidecar already keeps
    `crop` at the top level (`docs/02` §10), and `deny_unknown_fields` made the
    two layouts mutually unserializable. `ROTATE_RANGE` moved with them;
    `param_order.json` now tags each out-of-range entry with its `parent`
    (`adjustments` | `geometry`). `Adjustments` is down to 19 fields.
  - **Capture sharpening is now two stages** (`docs/03` §E3, `docs/06` §2): a
    fixed internal always-on baseline derived from the blur score
    (`docs/04` §5), plus the `sharpen_amount` slider applied on top of it.
    Neutral stays `0`, which now means "add nothing" rather than "no
    sharpening"; the UI copy says *additional* and Reset goes to 0, not to the
    auto baseline.
  - `AGENTS.md`: new rule — when asking the human to resolve a spec conflict,
    quote the file path and the exact lines verbatim for every side, and never
    present a remembered table as if it were read.

### Fixed

- **CI was red on every job (2026-12-15):** `actions/checkout` never initialised
  the pinned LibRaw submodule, so `libraw-sys` build scripts found no
  `src/demosaic`. All four jobs now check out submodules, and the build script
  fails with "run `git submodule update --init --recursive`" when the sources
  are absent. First green run: CI #3, all of `lint`, `deny`, `test (ubuntu)` and
  `test (windows)` passed.

### Added

### Added (P1-2 first stages, 2026-12-15)

- **B2, B3, C2 and C3 on the CPU reference path** (`at-pipeline-ref::stages`):
  fine white balance (Bradford adaptation, Kim et al. Planckian locus, ±60
  mired / ±0.02 Δuv at the slider ends), exposure (`RGB *= 2^ev`), whites/blacks
  and contrast (`Y' = 0.18·(Y/0.18)^γ`), all ratio-applied and all invertible.
  Every spec constant is quoted in the code with its docs/03 §5 line.
- **Stage tests:** 9 acceptance tests call `check_identity`, `check_monotonic`
  and `check_invertible` from the docs/03 §8 harness, plus numeric anchors
  (+1 EV doubles, C3 gamma 1.5, C2 points from the spec coefficients), and prove
  a neutral chain is a bitwise identity while the demo edit changes pixels.
- **CPU-reference goldens:** the golden harness now selects a renderer per case
  (`identity` for P0-8, `cpu_ref` for the new stages). Four `testdata/golden/cpu_ref/`
  images pin `demo_adjustments()` (EV +0.5, temperature +20, tint −10,
  blacks +15, whites +10, contrast +25). `just golden` reports 8 cases.
- **`PIPELINE_VERSION` 0.1.0 → 0.2.0** because the reference pipeline now
  produces pixel output for the first time; `param_order.json` regenerated.
- **Fuzz targets:** `fuzz_jpeg_decode` (JPEG/PNG/TIFF via `at-io`), `fuzz_sidecar`
  and `fuzz_icc`. `just fuzz-seeds` now also derives seeds into
  `testdata/fuzz/io/` (image containers, ICC profiles, sidecar JSON, each with an
  intact copy), and `just fuzz-smoke` runs the new `at-io` smoke test too:
  26 seeds, 5 images decoded, 3 profiles parsed, 1 sidecar parsed, 17 rejected.
- **ICC visual check:** `cargo run -p at-io --example icc_check` writes the P3
  and Adobe RGB gradient fixtures, their round trips (max diff 0.00000) and
  their sRGB renderings to git-ignored `testdata/previews/icc/`.
- **ADR 0000/0002** now link the zlib 1.4 and libjpeg-turbo 3.2.1 release notes,
  the ChangeLogs, and the CVE pages.


- **P1-2 start (2026-12-15):** `at-pipeline-ref::stage` defines the docs/03 §8
  contracts (identity, monotonic luma, invertibility per stage), the `Stage` and
  `InvertibleStage` traits and three harness checks
  (`check_identity`, `check_monotonic`, `check_invertible`) plus a
  deterministic sample grid. 8 tests pin the harness itself with stand-in
  stages, including tests that prove the checks *fail* on a shifted or folded
  stage. No stage pixel code yet.
- **ICC applied on decode and encode (2026-12-15, ADR 0004):**
  - `at-io::IccProfile` reads matrix/TRC profiles (`rXYZ`/`gXYZ`/`bXYZ` plus
    `curv`/`para`), classifies sRGB/Display P3/Adobe RGB and converts through
    XYZ D50 and Bradford adaptation to linear Rec.2020; encode is the exact
    inverse, so an export keeps its profile and colour.
  - sRGB is assumed only when no profile is present; a LUT-based, CMYK or
    truncated profile is a typed error instead of a wrong sRGB guess.
  - `at-color` gains `D50`, `ADOBE_RGB` and `bradford_adapt`.
  - `tools/make_icc.py` generates committed P3, Adobe RGB and sRGB fixtures
    (`.icc` + tagged PNG patches) from published primaries; 13 `at-io` tests
    now check chromaticities of the decoded primaries and profile round trips.
  - JPEG ICC is read from APP2 chunks and written with `add_icc_profile`; PNG
    `iCCP` is inflated/deflated with `miniz_oxide`. `lcms2` is not used.

- **Both codec paths now have samples (2026-12-15):** CC0 external-corpus
  entries `float_bayer_rggb16.dng` (16-bit float, Compression 8 → `USE_ZLIB`)
  and `lossy_jpeg_canon5d3.dng` (Compression 34892 → `USE_JPEG`), fetched by
  `just setup-corpus` with SHA-256 pins in `testdata/MANIFEST` and decoded by
  the manifest test when present. They stay out of git (28 MB) so the 50 MB
  committed budget holds.

- **HANDOFF (2026-12-15, updated):**

  **Done:**
  - D1 vibrance and saturation stage with OKLab/OKLCH color science, round-trip invariant output, g_skin band (centre 55°, half-width 25°), Cmax 64×64 table, ADR 0006 mirrored weight for negative vibrance, 11 property tests, round-trip invariant output.
  - PIPELINE_VERSION bumped to 0.5.0; golden cases added (color_patches + Fuji IT8 at sat +40/vib +40 and sat -50); ADR 0006 written into git (mirrored negative-vibrance weight, skin gain on both signs, 64×64 table with measured 0.041 worst off-grid error).
  - `cargo nextest run --workspace --no-fail-fast` shows 0 failed; `just ci`; push; `just verify-report` showing run for HEAD completed + success; then demo zip (3 scenes, left neutral, right saturation +40 / vibrance +40, correct aspect).
  - Known issues: d1_vibrance_prefers_low_chroma gain issue under investigation; reference Cmax bisection not fully integrated into runtime.
  **Done:**
  - bit_depth moved from Adjustments to be controlled via output bit-depth setting
  
  - filmic_curve clamp removed; exposure scale k added so scene 0.18 → display 0.46 ± 0.04 after sRGB OETF
  
  - filmic_curve now accepts scene-linear values > 1 (clamp removed)
  
  - F4 blue-noise dither uses the committed 64x64 tile `crates/at-pipeline-ref/src/data/blue_noise_64x64.bin` (4096 bytes, offset `(byte/255 - 0.5)/255`); 16-bit output skips dither (docs/03 §F4)
  
  - Tint sign fixed in the stage per docs/02 `tint: [-100,100] (+ magenta)`: `v -= DELTA_UV_PER_TINT * tint` in both `target_uv()` and `matrix()`; +100 tint on linear neutral gray gives `G < (R+B)/2` (magenta), -100 gives `G > (R+B)/2` (green)
  
  - Tint direction tests added: `tint_direction_image_effect` (image effect), `tint_6500k_uv_anchor` (separate CIE 1960 uv anchor at 6500 K, uv 0.20039, 0.31034), `tint_plus_minus_100_is_plus_minus_0_02_duv`
  
  - Temperature direction test added: `temperature_direction_plus100_warm_minus100_cool` (+100 → R > B, -100 → B > R on linear 0.18 gray)
  
  - Round-trip test automated: `round_trip_neutral_within_1_255` decodes display-referred sRGB gray ramp + color patches, converts to linear Rec.2020, renders with neutral Adjustments, quantizes (clip+scale), asserts ≤ 1/255 per channel. Goldens do not count as this test.
  
  - `render()` output transform fixed: removed duplicate `gamut_map_oetf` call; `gamut_map_oetf` now takes linear Rec.2020 input, reduces chroma in OKLab against the sRGB gamut, converts to linear sRGB, then applies `encode_srgb` (no early return on near-neutral chroma)
  
  - Golden renderer `CpuRef` fixed: no longer re-applies the sRGB OETF after `render()`; it clips and scales only (matches `to_srgb8` in demo.rs). Goldens regenerated.
  
  - `PIPELINE_VERSION` 0.3.0 → 0.4.0 in `crates/at-types/src/pipeline.rs`; `param_order.json` regenerated (`just gen-params`)
  
  - All 18 stage tests pass locally (`cargo test -p at-pipeline-ref --test stages`); workspace tests pass; `cargo nextest list` shows tint/round/dither/filmic/anchor tests; no `#[allow(dead_code)]` remains; every test fn has `#[test]`
  
  - param_order.json and sidecar fixture restored/updated without bit_depth
  
  **Not done:**
  - Delete remote master branch (blocked on user confirmation that main is the GitHub default branch; do not force-push)
  - Close P0-9 deferral after first successful fuzz-nightly run
  
  **Next 5 tasks:**
  1. Confirm main is the GitHub default branch, then delete remote `master`
  2. Close P0-9 deferral after first successful fuzz-nightly run
  3. Film curve anchor is via `gamut_map_oetf` (scene 0.18 → display ~0.46); wire filmic curve into the neutral chain if the spec path changes
  4. Keep HANDOFF updated in this file after each completed item
  5. Run `just ci` before each push
  
  **Known issues:**
  - Remote master deletion blocked on user confirmation
  - CI job logs require auth for full diagnosis (public REST API gives run/job conclusions only)

- **libjpeg-turbo 2.1.5.1 → 3.2.1 (2026-12-15):** version check against the
  upstream releases showed 2.1.5.1 (2023) no longer receives fixes and 3.2.1
  fixes CVE-2026-75466 and decoder overruns. The release tarball ships
  `src/wrapper/*`, so the C-only, no-CMake build still works; all 12/16-bit
  wrapper variants are compiled because 3.2.1's 8-bit library references them.
  Measured release-binary cost of both codecs: **+386,560 bytes** (was +224,768
  with 2.1.5.1). zlib 1.4 was re-checked and is the current release
  (2026-11-04, fixes CVE-2026-85091).

- **P1-1 — `at-io` (2026-12-15):**
  - `decode_file` reads JPEG (`zune-jpeg`), PNG (`png`, 8/16-bit) and TIFF
    (`tiff`, RGB/gray 8/16-bit) into **linear Rec.2020 f32**, normalised to
    `[0, 1]`: EOTF-decode sRGB, sRGB → XYZ → Rec.2020 (matrices from
    `at-color`). EXIF (make, model, ISO, shutter, aperture, focal length,
    orientation, `DateTimeOriginal`) fills `ImageMeta`; malformed EXIF never
    fails a decode.
  - `encode_file` writes JPEG (`jpeg-encoder`, quality 1–100), PNG and TIFF
    from that linear image. ICC and EXIF are copied **verbatim** for the same
    format: APP1/APP2 payloads through `add_app_segment`, PNG `iCCP`/`eXIf`
    chunks after `IHDR`. TIFF metadata copy and ICC *application* are **not**
    done: a non-sRGB profile is preserved but sRGB is assumed, and
    `meta.color_space` says so. 16-bit export and dithering are P1-7.
  - `*.atedit.json` sidecar (docs/02 §10): `schema: 1`, `pipeline_version`,
    `SourceRef { filename, size, sha256_head_1mb }`, mode, auto strength,
    adjustments, per-parameter state, last suggestion, look, crop, rotate,
    timestamp. `deny_unknown_fields`, range checks, schema check and
    `PARAM_ORDER` key check; atomic write (temp + rename). Committed fixture
    `testdata/sidecar/example.atedit.json`.
  - 8 tests: decode of the three formats, PNG near-lossless round trip, JPEG
    round trip with metadata, TIFF round trip, unsupported extension, corrupt
    bytes (no panic), sidecar round trip + schema/unknown-field rejection.

- **P0-7b — LibRaw codecs (2026-12-15, ADR 0002 option A):**
  - Vendored **zlib 1.4** (`crates/vendored/zlib`) and **libjpeg-turbo
    2.1.5.1** C-only (`crates/vendored/libjpeg-turbo`), later updated to 3.2.1
    (see above).
  - `libraw-sys/build.rs` compiles both, writes `jconfig.h`/`jconfigint.h`
    (no CMake), and defines `USE_JPEG` / `USE_ZLIB`; links `raw`, `jpeg`, `z`.
    Measured release-binary cost: **+224,768 bytes (+219 KiB)**.
  - `at_libraw_codec_features()` + `at_libraw_codec_selftest()` (embedded zlib
    round trip and a 633-byte baseline JPEG), exposed as
    `LibRawBackend::codec_features()` / `codec_selftest()` and asserted by
    `optional_codecs_are_compiled_and_work`.
  - **Exception logged:** no lossy-JPEG DNG or floating-point DNG sample exists
    in the corpus, so the test proves the linked codecs, not LibRaw's DNG
    branches (DEFERRED P0-7b).

- **P0-4 — CI (2026-12-15):** `.github/workflows/ci.yml` with four jobs
  (`lint`, `deny`, `test (ubuntu)`, `test (windows)`), every action pinned by
  commit SHA, `permissions: contents: read`, `lfs: false` by default and
  `lfs: true` + LFS cache only in the two test jobs, same steps as `just ci`,
  plus `cargo-deny` and `cargo-audit`. No repository secrets are used.

- **P0-9 — fuzz harness** (docs/09 §7):
  - `fuzz/` is a separate cargo-fuzz project (excluded from the workspace) with
    `fuzz_libraw_decode`; it writes each input to a temp file with an
    extension guessed from the magic bytes, decodes it, and asserts that a
    successful decode is still finite and in `[0,1]`.
  - `just fuzz-smoke` runs the 25 generated seeds on a stable toolchain:
    **25 seeds, 10 decoded, 15 rejected, 0 panics, ~21 s** (P0-9's 60 s smoke
    run). libFuzzer itself needs nightly + Linux/macOS; that and the ASan recipe
    are in `fuzz/README.md` and DEFERRED.
  - `fuzz_jpeg_decode` waits for `at-io` (P1-1); there is no JPEG decoder yet.

- **P0-8 — synthetic charts + golden harness**:
  - `tools/make_charts.py` (Python stdlib only) writes four deterministic 8-bit
    RGB charts into `testdata/charts/`: 16-step + continuous gray ramp, 24
    reference patches, Siemens star with scale rings, and a seeded noise patch.
  - `at-cli golden [--update]` reads `testdata/golden/cases.json`, renders each
    chart through a `Renderer` trait, and compares per-channel with the stated
    tolerance (0 for now). Expected PNGs are committed under
    `testdata/golden/`. `just golden` runs it; `just golden-update` refreshes.
  - **Deviation logged:** P0-8's *parity harness skeleton* is not built. It
    needs two backends to compare and therefore cannot be honest before
    `at-pipeline-ref`/`at-gpu` (docs/DEFERRED.md). The golden harness and charts
    do **not** need `at-pipeline-ref`: the registered renderer is `identity`,
    which pins the harness, PNG I/O and chart bytes until P1-2 plugs in stages.

- **`at-cli dump-preview <raw> <out.png>`** (P0-7 verification): half-size
  decode, fixed +1 EV exposure, sRGB OETF, 8-bit RGB PNG. Output goes to the
  gitignored `testdata/previews/` (`just dump-previews`). I viewed the Pixel,
  D2H and X-S10 previews: demosaic, exposure and colour are plausible.

- **P0-7 follow-up — decode tests pinned to `testdata/MANIFEST`**:
  - Every manifest sample with an `expected` block is decoded and checked for
    geometry, ISO, make/model, CFA, positive WB gains normalised to green,
    mean linear luminance range and `exposure_baseline_ev`.
  - The six samples and their pins: D2H NEF 2482×1648 ISO 200 GBRG,
    EOS R6 CR3 3407×2271 ISO 100 RGGB, ILCE-7S ARW 2784×1872 ISO 400 RGGB,
    X-S10 RAF 6246×4170 ISO 160 X-Trans, Pixel 4 XL DNG 3700×2774 ISO 40 RGGB,
    external Samsung SM-G950U DNG 2268×4032 ISO 50 GRBG. `just setup-corpus`
    verifies the Samsung file (already present), and the test runs it.
  - A test asserts LibRaw's output parameters against docs/03 §3.1:
    `output_bps=16`, `output_color=8` (Rec.2020), `gamm={1,1}`,
    `no_auto_bright=1`, `use_camera_wb=1`, `use_auto_wb=0`,
    `use_camera_matrix=1`, `user_qual=11` (DHT), `highlight=0`,
    `adjust_maximum_thr=0`, `fbdd_noiserd=0`.
  - Clean-error evidence for unsupported DNGs: garbage with a `.dng` extension
    is rejected. **No corpus file exercises `USE_JPEG`/`USE_ZLIB`**; patching the
    Pixel DNG's first SOF3 marker to SOF0 still decoded in LibRaw 0.22.3, so it
    is not a valid lossy-DNG sample. ADR 0002 lists the supply options for the
    human, with a deadline before Phase 0 exits.

- **P0-7 — LibRaw decode path** (docs/03 §3.1, docs/01 D2, ADR 0003):
  - `crates/libraw-sys`: `build.rs` compiles the vendored LibRaw **0.22.3**
    submodule (commit `cf02d66`) through `cc` with an explicit source list from
    upstream's `Makefile.am` — not a glob, because LibRaw's `*_ph.cpp`
    placeholders redefine real symbols. `LIBRAW_NODLL` for the static build.
    The submodule was actually at `master` although the commit that added it
    said "tag 0.22.3"; it is now checked out at the tag and `.gitmodules` no
    longer claims a `branch` that does not exist.
  - No bindgen (ADR 0003): `shim/at_libraw_shim.{h,cpp}` owns the `LibRaw`
    object and exposes 15 C functions. `libraw-sys` is `#![forbid(unsafe_code)]`;
    the `extern "C"` declarations and the safe wrapper stay in `at-raw`, one of
    the three crates CLAUDE.md §5b allows `unsafe` in. A test compares
    `sizeof(at_libraw_meta_t)` with the Rust `repr(C)` mirror, so layout drift
    fails CI.
  - GPL demosaic packs cannot be enabled silently: `build.rs` fails if
    `src/demosaic` gains any file outside the six CDDL/LGPL implementations,
    and a test asserts zero packs and DHT (`user_qual = 11`) as the demosaic.
  - `at-raw`: `RawBackend`, `DecodeOptions { half_size }`, `DecodedImage`
    (interleaved RGB f32, scene-linear Rec.2020, white level → 1.0), and
    `LibRawBackend` mapping LibRaw output to `ImageMeta` (orientation, CFA
    pattern from LibRaw's own `COLOR()` lookup, as-shot WB normalised to green,
    black/white levels, RFC 3339 capture time, `exposure_baseline_ev = 0`
    because `no_auto_bright` is set). Errors map LibRaw codes to
    `RawError::{Unsupported, Corrupt, TooLarge, Empty, UnexpectedFormat, Io}`;
    paths never appear in messages (privacy).
  - 12 integration tests: NEF, CR3, ARW, X-Trans RAF and phone DNG decode with
    finite pixels in `[0,1]`; half-size is ~¼ of the pixels; truncated,
    bit-flipped and random-garbage inputs error without panicking; ABI size;
    GPL/DHT build config; pinned version string.
  - `thiserror 2.0.21` and `cc 1.14.0` added, pinned in
    `docs/adr/0000-toolchain-pins.md`; `THIRD_PARTY_NOTICES.md` regenerated.
  - `USE_ZLIB` and `USE_JPEG` stay **off** for now: neither zlib nor libjpeg is
    vendored, and no committed sample needs them (DEFERRED(P0-7), ADR 0002).

- **P0-6 — `at-color`: colour science foundations** (docs/03 §1):
  - `Chromaticity` / `RgbPrimaries` with `D65`, `SRGB`, `DISPLAY_P3` and
    `REC2020` constants; RGB↔XYZ matrices are **computed** from primaries and
    white (f64 Gaussian elimination, f32 storage) — no matrix is typed from
    memory. Degenerate primary sets return `None` rather than panicking.
  - `Mat3` with f64 adjugate inversion and `distance_from_identity` for tests.
  - OKLab per Ottosson's definition using the **CSS Color 4 recalculated
    M1/M2** (64-bit refit for a consistent reference white — the docs/03 §1
    xy-derived D65; transcribed verbatim, accessed 2026-12-14) plus the
    `OkLch` polar form; inverse matrices are computed from the forward ones
    so both directions are exact inverses. White now lands on a = b = 0 at
    f32 (measured a = 0.0, b = −1.7e-8; Ottosson's original 10-dp constants
    left b ≈ −1.23e-4).
  - sRGB piecewise OETF/EOTF with exact `[0, 1]` endpoints (the power branch
    evaluates to 0.99999994 at 1.0 in f32), non-finite input → 0.
  - Gamut mapping by OKLCH chroma reduction at constant L and h: bisection
    with a documented `GAMUT_EPSILON = 1e-3` and a ≤ 12-iteration budget
    (docs/03 §1, docs/09 §5.8).
  - Numerical note in `oklab.rs`: where an LMS component crosses zero the
    cube root's infinite derivative amplifies f32 XYZ quantisation to ~5e-3;
    the spec's XYZ→OKLab→XYZ round trip is unaffected, and in-gamut colours
    never hit the case (docs/03 §7).
  - 24 tests: Rec.2020 Y row ≈ 0.2627/0.6780/0.0593, published sRGB→XYZ
    matrix, matrix columns reproducing each primary, white → L=1, a=b=0
    (tightened to 1e-6 after the CSS Color 4 matrix switch; was 5e-4 with
    the Ottosson-original constants), Ottosson's published XYZ→Lab pairs,
    sRGB reference OKLab values (tightened to 1e-5; measured worst 4.8e-7,
    was 1.2e-4), round-trip < 1e-5 in both directions (grid + property
    tests), OETF reference values + monotonicity, no NaN/Inf for pixels in
    [−0.1, 100] (docs/09 §5.4), gamut output in [0,1] after OETF and hue
    drift ≤ 2° (docs/09 §5.8), iteration budget, and degenerate primaries.
  - `proptest 1.12.0` (already pinned) as the crate's dev-dependency.

- **P0-5 — `at-types`: core value types** (first real code in the workspace):
  - `Adjustments` with all 21 fields, `clamp()`, `is_neutral()`, `get`/`set` by
    name, serde with `deny_unknown_fields`, and `to_normalized()` /
    `from_normalized()`.
  - `PARAM_ORDER` (17 continuous slider scalars) and `ML_OUTPUT_PARAMS`
    (10, as names + indices into `PARAM_ORDER`) — the Rust↔Python contract.
    Decision recorded in `docs/adr/0001-parameter-order.md`; `docs/02` §4 now
    lists both explicitly.
  - `ParamRange` with `clamp`, `contains`, `to_normalized`, `from_normalized`;
    `PARAM_RANGES` index-aligned to `PARAM_ORDER`. Normalization is anchored at
    neutral, so a neutral edit is the ML zero vector.
  - `param_order.json`, generated from the Rust constants by `just gen-params`
    and verified by a test so Rust stays the single source of truth.
  - `LookId` (Identity/Natural/Vivid/Soft/Mono), `Crop` (with `sanitize`),
    `ImageMeta` (hand-written `Debug` that redacts make, model and datetime),
    `PIPELINE_VERSION`.
  - 21 tests: docs/09 §5 items 3 and 4 (clamp idempotence, exact serde
    round-trip, no NaN/Inf) plus contract tests binding `PARAM_ORDER`, the
    struct fields, `PARAM_RANGES` and the generated JSON together.
  - First third-party dependencies, all from the `docs/01` approval table and
    pinned exactly: `serde 1.0.230`, `serde_json 1.0.157`, `proptest 1.12.0`
    (rows added to `docs/adr/0000-toolchain-pins.md`).
  - `THIRD_PARTY_NOTICES.md` now lists real crates; `about.toml` gained
    `private = { ignore = true }` so our own `LicenseRef-Proprietary` crates
    are excluded from third-party notices, mirroring `deny.toml`.

- **Test-data corpus for the decode path** (`testdata/`, human instruction
  2026-12-14): nine samples committed through git-lfs — 48,490,639 bytes of
  the 50 MB budget recorded in `testdata/MANIFEST`:
  - raw.pixls.us CC0: Nikon D2H 12-bit lossy NEF, Canon EOS R6 CR3, Sony
    ILCE-7S 14-bit ARW, Fujifilm X-S10 14-bit X-Trans RAF, Google Pixel 4 XL
    phone DNG — each sha256 verified against the checksum the site publishes
    next to the file.
  - files-sample.com CC0: baseline (SOF0, not progressive) 8-bit JPEG,
    1920×1280.
  - libtiff `pics-3.8.0` public domain (`depth/README.txt` states verbatim:
    “These files are hereby placed in the public domain.”): 16-bit RGB TIFF
    (BitsPerSample 16,16,16), 73×43.
  - Derived deterministically from the NEF: a 256 KiB truncated copy and a
    full copy with exactly one bit flipped (byte offset 4096, XOR 0x01) for
    robustness tests — `just corrupt-samples` regenerates and re-verifies
    them against the manifest.
  - `testdata/MANIFEST` pins license, source URL, camera model, byte count
    and sha256 per file; it is the single source of truth for the corpus
    tools and records what was deliberately not fetched (CR2, ORF/RW2/PEF/SRW,
    a photo-sized 16-bit TIFF, progressive/CMYK JPEG).
  - The Samsung SM-G950U phone DNG (18,725,824 bytes) overflows the budget:
    it lives in gitignored `testdata/corpus/`, fetched and checksummed by
    `just setup-corpus` (retry with backoff) and verified offline by
    `just check-corpus`. The raw.pixls.us Samsung SM-G973U entry was
    rejected — its bytes are a JPEG (`FF D8 FF E0`), not a DNG.
  - git-lfs: `testdata/raw/**` tracked in `.gitattributes`; the LFS hook
    blocks merged into `.githooks/` per `git lfs update --manual`
    (`pre-push` keeps `just test` first, then uploads LFS objects).

- **P0-9 fuzz seeds + follow-up confirmations (human instruction, 2026-12-14):**
  - `tools/make_fuzz_seeds.py` derives **25 corrupt variants** from the five
    committed RAWs — header flip (byte 0 XOR 0x01), mid-data flip (byte
    `size/2`), and truncation at 25/50/90% — into gitignored `testdata/fuzz/`
    with a `SEEDS.json` index. Nothing corrupt is committed; `just fuzz-seeds`
    regenerates, `just check-fuzz-seeds` verifies against the sources (which
    are themselves pinned in `testdata/MANIFEST`).
  - `testdata/MANIFEST` now carries the **verbatim license quote** for
    `baseline_1920.jpg`: “CC0 1.0 (Public Domain) Free for personal and
    commercial use, no attribution required.” from
    https://files-sample.com/sample/images/jpg (section headed “Licence”),
    re-verified 2026-12-14.
  - `docs/DEFERRED.md` gained the **binding LFS-in-CI policy** for when
    `ci.yml` lands (P0-4): LFS checkout only in jobs that read `testdata/`,
    `GIT_LFS_SKIP_SMUDGE=1` elsewhere, LFS object cache keyed on the MANIFEST,
    and the **GitHub LFS quota risk** (Free/Pro: 10 GiB storage + 10 GiB
    bandwidth/month, charged to the repo owner for every CI download; $0
    budget blocks LFS for the rest of the month on overage).

### Fixed

- `just notices` rendered HTML-escaped quotes (`&quot;`) inside the Markdown
  license blocks and repeated one `## <license>` heading per distinct license
  text. The template now uses unescaped output and `###` per entry, with the
  crates that ship each text listed underneath.

- Decisions recorded 2026-12-14 (human escalation round, docs/13 §7):
  - **License:** proprietary for now — `license = "LicenseRef-Proprietary"` with
    `publish = false`; the human makes the final call before any public release.
  - **P0-4 skipped for now:** CI skeleton is blocked on a private GitHub remote.
    This is a deliberate deviation from roadmap order, logged here and in
    `docs/DEFERRED.md` (not done silently).
  - **Python for ML:** `ml/` will be pinned to 3.12/3.13 via `uv`, not the
    system 3.15.2 (see `docs/adr/0000-toolchain-pins.md`).
  - `docs/DEFERRED.md` now tracks every `DEFERRED(<id>)` job until a remote
    exists and issues can be opened.
  - `AGENTS.md` added, pointing at `CLAUDE.md` as the canonical instructions.

- Phase 0 foundation (roadmap P0-1, P0-2, P0-3, P0-10):
  - Cargo workspace with all eleven crates from `docs/02` §1 as empty libs
    (`at-types`, `at-color`, `at-raw`, `at-io`, `at-analysis`,
    `at-pipeline-ref`, `at-gpu`, `at-ml`, `at-engine`, `at-ffi`, `at-cli`).
  - Pinned toolchain (`rust-toolchain.toml`), `rustfmt.toml`, `clippy.toml`.
  - `justfile` with every command named in `CLAUDE.md` §5; not-yet-implemented
    jobs print `DEFERRED(<roadmap-task-id>)` instead of failing.
  - `deny.toml` implementing the license policy from `docs/10`.
  - Git hooks (`.githooks/`): pre-commit runs `just fmt-check` + `just clippy`,
    pre-push runs `just test`.
  - Project skills under `.opencode/skills/` implementing the subagents
    suggested in `docs/13` §5.
  - Toolchain pins recorded in `docs/adr/0000-toolchain-pins.md`.

[Unreleased]: https://example.invalid/autotone/compare/HEAD
