# 09 — Testing, QA & Benchmarks

## 1. Test pyramid

| Layer | Tools | What |
|---|---|---|
| Unit | `cargo nextest`, `pytest` | Color math, each pipeline stage, analysis functions, state machine, sidecar IO |
| Property | `proptest`, `hypothesis` | Identity at neutral, monotonicity, range clamping, round-trips, no NaN/Inf, Locked-param invariant |
| Golden image | custom harness (`at-cli golden`) | Fixed inputs + params → expected PNG/EXR within tolerance |
| Parity | `just parity` | CPU-ref vs GPU; Rust vs PyTorch ops; ONNX vs PyTorch; Native vs LibRaw backend |
| Fuzz | `cargo-fuzz` (libFuzzer) | Decoders (LibRaw wrapper, JPEG/PNG/TIFF paths), sidecar parser, manifest parser |
| Integration | Rust integration tests | Open → suggest → render → export → reload sidecar |
| E2E | Playwright (desktop), Android instrumented/Espresso, XCUITest (later) | User flows |
| Performance | `criterion`, device lab | Budgets in CLAUDE.md §8 |
| Visual QA | Manual checklist + A/B tool | Subjective quality on the corpus |

## 2. Tolerances

| Comparison | Tolerance |
|---|---|
| Same backend, same version, same input | **bit-exact** |
| CPU-ref vs GPU (display 8-bit output) | mean ΔE00 ≤ 0.2; p99 ≤ 1.0; max abs diff ≤ 2/255 on ≥ 99.9% pixels |
| Rust vs PyTorch differentiable ops (float) | max abs ≤ 2e-3; mean ΔE00 ≤ 0.1 |
| ONNX FP32 vs PyTorch | max abs ≤ 1e-3 on outputs |
| ONNX FP16/INT8 vs FP32 | parameter MAE ≤ 0.01 (normalized) and metric deltas within release gates |
| NativeBackend vs LibRawBackend | mean ΔE00 ≤ 0.5; p99 ≤ 2.0 |
| Preview (proxy) vs export (full-res, downscaled to proxy size) | mean ΔE00 ≤ 0.5 |
| Camera live preview vs captured result | mean ΔE00 ≤ 3 |

## 3. Test corpus (`testdata/` small + external large set)

**Committed (git-lfs, ≤ 50 MB total):** synthetic charts (gray ramps, ColorChecker-like patches, Siemens star, noise patches, clipped gradients) + ~12 small real crops with permissive licenses (own shots).
**External corpus (≥ 150 RAWs + 100 JPEG/HEIC; checksummed manifest; fetched by `just setup-corpus`):**

- Brands: Nikon (NEF), Canon (CR2/CR3), Sony (ARW), Fujifilm (RAF, **X-Trans**), Olympus/OM (ORF), Panasonic (RW2), Pentax (PEF), Samsung (SRW), phone DNGs (Pixel, Samsung, Xiaomi), iPhone ProRAW.
- Scenes: low light/night, backlit/silhouette, high key (snow/beach), low key, mixed lighting, tungsten/fluorescent/LED, landscapes, portraits across a wide range of skin tones, macro, food, interiors, product, B&W-suited, astrophotography, long exposure, extreme ISO (≥ 25,600), blown highlights, motion blur, out-of-focus.
- Files: truncated/corrupt, weird dimensions (1×N, huge panoramas), multi-frame DNG, unusual orientations, embedded wrong ICC, 16-bit TIFF.
- Provenance and license recorded per file.

*Status (2026-12-14, P0-7/P0-8): all six RAW samples decode (NEF, CR3, ARW,
X-Trans RAF, Pixel DNG, external Samsung DNG) and each is pinned in
`testdata/MANIFEST` by geometry, ISO, CFA and mean linear luminance; the four
synthetic charts are in `testdata/charts/` and the golden harness compares them
(`just golden`). The first samples are in — nine CC0/public-domain files
fetched on the human's instruction (raw.pixls.us: NEF, CR3, ARW, X-Trans RAF,
Pixel phone DNG; files-sample.com: baseline JPEG; libtiff pics: 16-bit RGB
TIFF; plus a truncated and a bit-flipped NEF derived from the first), 48,490,639
of the 50,000,000 budget bytes committed through git-lfs, provenance and sha256
per file in `testdata/MANIFEST`. The Samsung phone DNG overflows the budget and
lives in the external corpus (`just setup-corpus`). Synthetic charts land with
P0-8; own-shot crops, the remaining LibRaw formats (CR2, ORF, RW2, PEF, SRW)
and the ≥150-RAW volume are still outstanding.*

## 4. Golden image tests

- Harness renders `(input, Adjustments, backend)` → compares with stored expected using the tolerances above; on failure writes `diff.png`, `actual.png`, JSON report.
- `just golden --update` regenerates (requires `PIPELINE_VERSION` bump in the same commit; CI enforces).
- Goldens stored as PNG 16-bit (lossless) in git-lfs.

## 5. Property tests (must exist)

1. Neutral `Adjustments` ⇒ render equals base render (identity) within 1e-6 per stage.
2. Each of exposure/contrast/whites/blacks is **monotone** in its slider for a fixed pixel.
3. `Adjustments::clamp` idempotent; serde round-trip exact.
4. No NaN/Inf for random pixels in [−0.1, 100] × random params.
5. Locked-param invariant: no sequence of `EditAction`s other than `Unlock`/`SetParam(on that param)` changes a locked value.
6. Auto-strength: `s=0` ⇒ neutral for Auto params; `s=1` ⇒ suggestion; linear in between.
7. Undo/redo: any action sequence followed by full undo returns the initial state; redo restores.
8. Gamut map: output always within [0,1] (after OETF); hue preserved within 2° for in-range chroma reductions.
9. Sidecar: save → load → render equals original render (bit-exact on same backend).

## 6. Performance benchmarks & gates

`criterion` benches per stage and end-to-end on fixed inputs (12 MP, 24 MP, 45 MP). CI compares to the stored baseline (`bench/baseline.json`); **> 10% regression fails the build** unless an ADR documents why. Device lab results are tracked in `bench/devices/*.json` per release.

| Benchmark | Gate |
|---|---|
| Decode half-size 24 MP RAW (desktop) | ≤ 400 ms |
| Suggest (classical) on 1024-px proxy | ≤ 60 ms desktop, ≤ 200 ms mid phone |
| ParamNet | ≤ 10 ms desktop, ≤ 30 ms mid phone |
| Preview render 2048 px (GPU) | ≤ 16 ms desktop mid-GPU, ≤ 33 ms mid phone |
| Export 24 MP (GPU) | ≤ 4 s desktop, ≤ 10 s mid phone |
| Peak RSS 45 MP export | ≤ 1.2 GB desktop, ≤ 600 MB mobile |

## 7. Fuzzing

- Targets: `fuzz_libraw_decode`, `fuzz_jpeg_decode`, `fuzz_png_tiff`, `fuzz_sidecar`, `fuzz_manifest`, `fuzz_adjustments_json`.
- Seed corpus from the test corpus (truncated/bit-flipped).
- Nightly CI run 30+ min per target; crashes/timeouts/OOM (> 2 GB) are P0. ASan/UBSan builds for the C++ LibRaw path.
- Corpus and crash artifacts are stored; each fixed crash adds a regression test.

## 8. Subjective quality evaluation tool

`tools/ab_review/` — local web app showing randomized A/B pairs (neutral/classical/ML/hybrid/competitor-export-by-user), records preference, exports CSV with rater ID. Raters see no labels; order randomized; ties allowed. Used for ML release gates (docs/05 §9) and look tuning.

## 9. Manual QA checklist (each release candidate)

- [ ] Open each format in §3 (smoke) on Windows + Android.
- [ ] Auto on 30 representative images: no ugly failures; screenshot sheet reviewed.
- [ ] Slider sweep on 5 images: no banding, halos, color shifts, or flicker.
- [ ] Highlights: clipped skies neutral (no magenta/cyan shifts).
- [ ] Skin tones plausible across the skin-tone set.
- [ ] Noise: ISO 25,600 image keeps texture, no blotches/worms.
- [ ] Export metadata: EXIF present, orientation correct, GPS stripping works, ICC embedded.
- [ ] Sidecar round-trip; app update keeps sidecars readable.
- [ ] Low-disk, low-memory, offline, airplane mode, interrupted export.
- [ ] Accessibility pass (keyboard-only, screen reader).
- [ ] Licenses screen contains all third-party notices.

## 10. Quality bars to merge (CI-enforced)

`just ci` green: fmt, clippy `-D warnings`, nextest, deny, golden, parity (CPU-ref vs lavapipe GPU), benches within gate, fuzz smoke (60 s per target), `cargo doc` without warnings, TS typecheck + lint + unit tests, Kotlin lint + unit tests, Python ruff + pytest.

## 11. Bug triage

P0: crash/corruption/data loss, security, legal. P1: wrong color/tone output, major perf regressions. P2: UX issues. Every P0/P1 fix ships with a regression test.
