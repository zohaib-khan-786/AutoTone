# 12 — Roadmap: Phases, Tasks, Acceptance Criteria

Work **top to bottom**. Do not start a phase until the previous phase's exit criteria are met. Effort: S (≤ 1 day), M (2–4 days), L (1–2 weeks), XL (> 2 weeks) for a human+agent pair. Each task = one or a few PRs. Check boxes in the PR when done.

---

## Phase 0 — Foundation (target: 1–2 weeks)

| ID | Task | Effort | Acceptance |
|---|---|---|---|
| P0-1 ✅ | Repo + Cargo workspace with all crates as empty libs per docs/02 | S | `cargo build --workspace` passes |
| P0-2 ✅ | `rust-toolchain.toml`, `rustfmt.toml`, clippy config, `justfile` with all commands in CLAUDE.md §5 | S | `just ci` runs (even if some jobs are placeholders marked DEFERRED with issue links) |
| P0-3 ✅ | `deny.toml` + `cargo-deny` + `cargo-audit` + notices generation (`cargo-about`) | S | `just deny` green; `THIRD_PARTY_NOTICES.md` generated |
| P0-4 ✅ | CI skeleton (docs/11 §2: `ci.yml`): lint, deny, test on ubuntu + windows, SHA-pinned actions, LFS only where needed | M | PR checks run green on Linux and Windows |
| P0-5 ✅ | `at-types`: `Adjustments`, ranges, clamp, serde, `PARAM_ORDER` JSON export, `PIPELINE_VERSION` | S | Unit + property tests (docs/09 §5.3) pass |
| P0-6 ✅ | `at-color`: primaries→matrices, OKLab/OKLCH, sRGB/P3 OETF, gamut map (CPU) | M | Tests per docs/03 §1; round-trip < 1e-5 |
| P0-7 ✅ | LibRaw vendoring: submodule, `libraw-sys` (no bindgen — narrow C shim, see ADR 0003), `build.rs` (demosaic packs OFF; zlib 1.4 + libjpeg-turbo 3.2.1, ADR 0002 option A), safe wrapper `at-raw::LibRawBackend` | L | Decodes sample NEF/CR3/ARW/DNG/RAF to linear Rec.2020 f32 with metadata; build-config test asserts GPL packs disabled |
| P0-8 ✅ | Golden-image harness + `testdata/` synthetic charts (parity skeleton **deferred** until two backends exist — see docs/DEFERRED.md) | M | `just golden` runs on synthetic charts |
| P0-9 ✅ | Fuzz harness for LibRaw wrapper with seed corpus (JPEG target waits for P1-1) | M | 60 s smoke run passes, ASan build documented |
| P0-10 ✅ | `docs/adr/0000-toolchain-pins.md` recording verified current versions | S | File lists every pinned tool/crate with date |

**Exit:** workspace builds on Windows + Linux CI; LibRaw decode proven on corpus subset; legal tooling green.

---

## Phase 1 — Core engine + classical auto + CLI (target: 3–4 weeks)

| ID | Task | Effort | Acceptance |
|---|---|---|---|
| P1-1 ✅ | `at-io`: decode/encode JPEG/PNG/TIFF, ICC + EXIF preservation, sidecar read/write + schema tests (ICC *application* deferred to P1-7) | M | Round-trip tests; metadata preserved; sidecar fixtures |
| P1-2 🚧 | `at-pipeline-ref`: all stages B1–F5 per docs/03 (CPU, rayon, f32), tile-aware. Landed: contracts harness and B2/B3/C2/C3 with CPU-reference goldens (`PIPELINE_VERSION` 0.2.0) | XL | Stage identity/monotonic property tests; goldens on synthetic + 10 real images |
| P1-3 | `at-analysis`: stats, histograms, noise σ, blur score, key, color cast (docs/04 §1) | L | Synthetic validation (docs/04 §10) |
| P1-4 | Classical auto: exposure, WB, tone, sharpen, NR, color (docs/04 §2–8) → `Suggestion` | L | Corpus run: median |EV error| ≤ 0.35 vs expert-eye reference set; no catastrophic fails on 100 images |
| P1-5 | `at-engine`: `Engine`, `Session`, edit state machine, undo/redo, caches | L | UX invariants (docs/06 §12) as tests |
| P1-6 | `at-cli`: `auto`, `analyze`, `render --adjustments json`, `export`, `golden`, `bench` | M | `autotone auto in.NEF out.jpg` works end-to-end |
| P1-7 | Export pipeline: resize, output sharpen, dither, metadata, 8/16-bit | M | Export matches golden; metadata tests |
| P1-8 | Display-referred path (JPEG) with identity base curve | M | No double tone-mapping test: JPEG at neutral stays within ΔE00 ≤ 0.5 |
| P1-9 | Benchmarks (criterion) + baseline file + regression gate | M | `just bench` gates enabled |

**Exit:** CLI produces good-looking auto results on the corpus using the CPU reference path; all property/golden tests green; benchmarks recorded.

---

## Phase 2 — GPU pipeline + Windows semi-auto app (target: 4–6 weeks)

| ID | Task | Effort | Acceptance |
|---|---|---|---|
| P2-1 | `at-gpu`: device mgmt, WGSL shaders for every stage, buffer pools, tiling scheduler, fallback logic | XL | CPU-ref vs GPU parity within docs/09 §2 on lavapipe + 2 real GPUs |
| P2-2 | Global pre-pass + stage caching (docs/02 §2) | M | Slider on stage N re-runs only N..end (test via counters) |
| P2-3 | Preview latency optimization to budgets | M | ≤ 16 ms @2048 desktop mid-GPU |
| P2-4 | Tauri app shell, IPC, `preview://` protocol, Viewer, Histogram | L | Open file → neutral preview; zoom/pan |
| P2-5 | Sliders + ParamGroups + Auto button + Auto strength + ghost ticks + chips + undo/redo | L | UX checklist docs/06 §12 passes in E2E |
| P2-6 | Before/after, split view, clipping overlays | M | E2E tests |
| P2-7 | Export dialog + progress + cancel; sidecar auto-save | M | Round-trip identical render |
| P2-8 | Decoder sandbox child process (Windows Job Object) | M | Crash/fuzz tests keep app alive |
| P2-9 | Installer (NSIS/MSI), file associations, single instance, signing pipeline (docs/11 §4) | L | Signed installer installs/uninstalls cleanly on clean Win10/11 VM |
| P2-10 | Windows test matrix runs (docs/07 §8) | M | Report committed in `docs/reports/` |

**Exit:** a signed Windows beta with Auto + semi-auto (classical suggestions), GPU real-time sliders, sidecars, export. **Internal beta checkpoint.**

---

## Phase 3 — ML auto (ParamNet) (target: 6–8 weeks, parallelizable with Phase 2)

| ID | Task | Effort | Acceptance |
|---|---|---|---|
| P3-1 | `ml/` project scaffold (uv/pip, ruff, pytest, Hydra configs, MLflow) | S | `just ml-test` passes |
| P3-2 | Differentiable renderer `ops_torch` + parity fixtures from Rust | L | Parity per docs/09 §2 |
| P3-3 | Dataset tooling: manifest, license column, splits, loaders, **prototype on a research set** | M | Loader tests; `--commercial` guard works |
| P3-4 | Label fitting (L1) + residual filtering | M | ≥ 70% of pairs fit with ΔE00 ≤ 8 on prototype set |
| P3-5 | Train ParamNet-A baseline (raw) + eval harness (docs/05 §8–9) | L | Report: ΔE00 vs neutral/classical |
| P3-6 | Feature extraction parity (Rust vs Python) + manifest | M | ≤ 1e-4 diff |
| P3-7 | ONNX export, FP16, ORT minimal build, parity checks | M | ONNX ≈ PyTorch (tolerances) |
| P3-8 | `at-ml`: `Predictor`, `OrtPredictor`, `TractPredictor`, timeout/fallback, hybrid blend (docs/04 §9) | L | Integration tests; failure injection tests |
| P3-9 | JPEG variant `paramnet_jpeg` | M | Gates for JPEG set |
| P3-10 | **Commercial dataset program kickoff**: contributor agreements, style guide, capture plan, retoucher contracts | L (non-code) | Human-approved docs; first 500 images ingested |
| P3-11 | Train shipping models on cleared data; release gates (docs/05 §9); `MODEL_CARD.md` | XL | All gates pass; fairness report |
| P3-12 | Integrate into app: confidence UI, "Using classical" fallback notes | S | E2E tests |

**Exit:** hybrid ML suggestion shipping in desktop beta; model card + license audit complete.

---

## Phase 4 — Android app (target: 6–8 weeks)

| ID | Task | Effort | Acceptance |
|---|---|---|---|
| P4-1 | `at-ffi` UniFFI interface, Kotlin bindings, cargo-ndk build, 16 KB alignment check | L | Kotlin unit test opens sample DNG via engine |
| P4-2 | Compose UI: gallery (SAF/Photo Picker), editor, sliders, histogram, compare, export | XL | UX checklist (docs/06 §12) |
| P4-3 | Frame transfer optimization (copy → shared buffer if needed; ADR) | M | Preview ≤ 33 ms mid device |
| P4-4 | WorkManager batch export, MediaStore saving, sidecar storage | M | Instrumented tests |
| P4-5 | Thermal/memory handling, CPU fallback ("Slower mode") | M | Low-end device tests pass |
| P4-6 | Device lab benchmarks + fixes | L | Report per docs/08 §4 |
| P4-7 | Play listing, data safety, privacy policy, closed testing | M | Pre-launch report clean |

**Exit:** Android beta on closed testing track; parity results vs Windows documented.

---

## Phase 5 — Looks, personalization, batch, extras (target: 4–6 weeks)

| ID | Task | Effort | Acceptance |
|---|---|---|---|
| P5-1 | Look fitting tool and shipped looks (docs/03 §9) | L | ΔE00 criteria met; provenance recorded |
| P5-2 | Fitted base curve LUT replaces parametric fallback | M | Goldens updated, `PIPELINE_VERSION` bumped |
| P5-3 | On-device personalization (docs/05 §14) + UI toggle/reset | L | Offline replay test shows improvement on simulated user |
| P5-4 | Batch mode + sync adjustments + export presets | L | E2E |
| P5-5 | Crop/straighten (manual + auto horizon) | M | Tests |
| P5-6 | Dehaze + deblur (beta) | M | Opt-in, default 0 |
| P5-7 | SQLite catalog (recents, ratings) | M | Migration tests |

---

## Phase 6 — Camera module (Android) (target: 6–8 weeks)

| ID | Task | Effort | Acceptance |
|---|---|---|---|
| P6-1 | CameraX preview/capture; permissions; settings | L | Smoke tests on lab devices |
| P6-2 | Analysis stream → classical stats (+ ParamNet-lite) with smoothing | L | ≥ 30 fps preview with analysis |
| P6-3 | Live auto-tone preview shader (shared math) + histogram + zebra | L | Preview-vs-capture ΔE00 ≤ 3 |
| P6-4 | RAW (DNG) capture via Camera2 interop; JPEG+DNG | L | DNG opens in editor + third-party |
| P6-5 | Hints (exposure compensation suggestions), capture→editor flow | M | UX tests |
| P6-6 | Camera lab matrix + edge cases | L | Docs/08 §3.5 checklist |

---

## Phase 7 — iOS + NativeBackend (target: 8–10 weeks)

| ID | Task | Effort | Acceptance |
|---|---|---|---|
| P7-1 | iOS build: XCFramework, UniFFI Swift, CDDL LibRaw path, SwiftUI app | XL | TestFlight beta |
| P7-2 | iOS camera (Bayer RAW / ProRAW) | L | Same acceptance as Android camera |
| P7-3 | `NativeBackend` Bayer: black level, WB, MHC demosaic (preview), edge-directed demosaic (export) on GPU | XL | Parity vs LibRaw (docs/09 §2) |
| P7-4 | X-Trans decision: keep LibRaw path or implement | M | ADR |
| P7-5 | macOS/Linux desktop builds (optional) | L | CI artifacts |

---

## Phase 8 — Hardening & 1.0 (target: 4–6 weeks)

| ID | Task | Effort | Acceptance |
|---|---|---|---|
| P8-1 | Security review: fuzz 2 h/target, dependency audit, sandbox review, threat model doc | L | Findings triaged |
| P8-2 | Legal review package: notices, dataset audit, trademark clearance, privacy policy | M | Human + counsel sign-off |
| P8-3 | Signed OTA model updates (Ed25519) | M | Tamper tests |
| P8-4 | Accessibility + localization pass | M | Reports |
| P8-5 | Perf/battery tuning, memory leak soak tests | M | Budgets met on lab devices |
| P8-6 | Opt-in data contribution program (if approved) | L | Consent flows, revocation, legal OK |
| P8-7 | 1.0 release process (docs/11 §5) | M | Staged rollout, runbook |

---

## Agent kickoff prompt (paste into Claude Code at repo root)

```
Read CLAUDE.md, then docs/00-OVERVIEW.md, docs/01-STACK-DECISIONS.md, docs/02-ARCHITECTURE.md,
docs/12-ROADMAP.md and docs/13-AGENT-WORKFLOW.md.
Start Phase 0. For each task: restate acceptance criteria, write the tests first where applicable,
implement, run `just ci`, update docs/CHANGELOG, and open a small PR-sized commit series.
Verify current stable versions of every tool/crate before pinning (do not trust versions written in the docs)
and record them in docs/adr/0000-toolchain-pins.md.
Do not add dependencies outside the approved list in docs/01 without asking.
If any spec conflicts with reality (API changed, license differs), stop, write an ADR proposal, and ask me.
Begin with P0-1 and P0-2, then report status.
```
