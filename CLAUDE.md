# CLAUDE.md — Autotone (working codename)

> Rename freely, but run a trademark search before launch. Never use camera-vendor names (Nikon, Canon, Sony, etc.) in product naming, UI strings, preset names or marketing.

## 1. What we are building

A **production-grade, auto and semi-auto photo correction engine** plus apps:

- **Engine (Rust):** RAW/JPEG in → scene-linear pipeline → corrected image out. Automatically fixes exposure, white balance, contrast, highlights/shadows, saturation/vibrance, noise and sharpness.
- **Auto mode:** one tap, the engine suggests a full parameter set.
- **Semi-auto mode:** the same suggestion is loaded into sliders; the user overrides any of them (non-destructive).
- **Apps:** Windows desktop (Tauri 2 + React), Android (Kotlin + Compose), iOS later (SwiftUI). All share the same Rust engine.
- **Camera features (later phase):** live auto-tone preview, RAW capture, post-capture suggestion.

We build our own pipeline on **LibRaw** (RAW decode) + our own color/tone/detail code + a small **ML model that predicts adjustment parameters**. We do NOT use, copy, dump or reverse-engineer any camera-vendor firmware or processor code. See `docs/10-LEGAL-LICENSING-PRIVACY.md`.

## 2. Read order (before writing any code)

1. `docs/00-OVERVIEW.md` — scope, goals, non-goals, assumptions
2. `docs/01-STACK-DECISIONS.md` — chosen stack, pros/cons, revisit triggers
3. `docs/02-ARCHITECTURE.md` — crates, data flow, public API, sidecar schema
4. `docs/03-IMAGE-PIPELINE-SPEC.md` — every pipeline stage, formulas, ranges
5. `docs/04-CLASSICAL-AUTO-SPEC.md` — analysis + rule-based auto algorithms
6. `docs/05-ML-SPEC.md` — models, datasets, training, export, personalization
7. `docs/06-UX-SPEC.md` — modes, sliders, behaviors
8. `docs/07-DESKTOP-WINDOWS.md`, `docs/08-MOBILE.md`
9. `docs/09-TESTING-BENCHMARKS.md`, `docs/10-LEGAL-LICENSING-PRIVACY.md`, `docs/11-CICD-RELEASE.md`
10. `docs/12-ROADMAP.md` — phased tasks with acceptance criteria (**work from this**)
11. `docs/13-AGENT-WORKFLOW.md` — how to work, commit, review, escalate

Only load the docs relevant to the current task. They are long on purpose.

## 3. Stack summary (details and trade-offs in docs/01)

| Layer | Choice |
|---|---|
| Core language | Rust (stable, pinned in `rust-toolchain.toml`) |
| RAW decode | LibRaw (C API via own `libraw-sys` + safe wrapper), **CDDL license option** for static/iOS builds |
| Image ops | Own pipeline: WGSL compute shaders on **wgpu** + CPU reference implementation (rayon) |
| Color | Own OKLab/OKLCH + matrices derived from primaries; **lcms2** for ICC |
| Inference | **ONNX Runtime** (`ort`), DirectML on Windows, XNNPACK/CPU on Android, CoreML on iOS; `Predictor` trait hides it |
| Desktop | **Tauri 2** + React + TypeScript + Vite |
| Android | Kotlin + Jetpack Compose + CameraX/Camera2; engine via **UniFFI** |
| iOS | SwiftUI + AVFoundation; engine via UniFFI (later) |
| ML training | Python + PyTorch, ONNX export, onnxruntime parity checks |
| Build/CI | Cargo workspace, `just`, GitHub Actions, cargo-ndk |

## 4. Repository layout

```
crates/  at-types at-color at-raw at-io at-analysis at-pipeline-ref at-gpu at-ml at-engine at-ffi at-cli
apps/    desktop/ (Tauri)  android/  ios/
ml/      autotone_ml/ (data, models, ops_torch, losses, train, export, eval)  configs/
tools/   scripts (dataset fetch, look fitting, parity checks, license audit)
testdata/ small committed samples (git-lfs)   third_party/ (libraw submodule, license texts)
docs/    specs (this set)   docs/adr/ architecture decision records
```

## 5. Commands (create the `justfile` in Phase 0; keep these names stable)

```
just setup        # install toolchains, hooks, fetch testdata
just build        # cargo build --workspace
just test         # cargo nextest run --workspace + ml unit tests
just lint         # cargo fmt --check, clippy -D warnings, eslint, ktlint
just deny         # cargo deny check (licenses, advisories, bans)
just parity       # CPU-vs-GPU and Rust-vs-PyTorch parity suites
just bench        # criterion benchmarks + regression gate
just golden       # golden-image tests (tolerance-based)
just cli -- auto in.NEF out.jpg
just desktop      # tauri dev
just ci           # everything CI runs, locally
```

## 6. Non-negotiable rules

1. **Legal:** no GPL/AGPL/LGPL-static code in shipped binaries except as allowed in docs/10. `just deny` must pass. Never copy code from RawTherapee, darktable, Magic Lantern, Nikon Hacker, CHDK, or any firmware dump. Algorithms from papers are fine; implement them yourself.
2. **No vendor naming** in code identifiers exposed to users, UI strings, presets or docs shipped to users.
3. **Privacy:** images never leave the device unless the user explicitly opts in per image. Telemetry is opt-in and contains no pixels, filenames or GPS.
4. **Determinism:** same input + same `Adjustments` + same `pipeline_version` ⇒ identical output on the same backend; across backends within the tolerances in docs/09.
5. **One source of truth:** all slider math lives in the engine. UIs never re-implement tone/color math.
6. **Scale-independent parameters:** spatial radii are defined relative to image size (docs/03 §2), so preview matches export.
7. **Untrusted input:** every decoder path is fuzzed; panics must never cross FFI; no `unwrap()` outside tests.
8. **Tests first for math:** every pipeline stage ships with unit tests, a PyTorch/NumPy parity fixture (where differentiable) and a golden image.
9. **No silent behavior changes:** changing any pixel output bumps `PIPELINE_VERSION` and regenerates goldens in the same PR.
10. **Production quality only:** no TODO stubs on the main path, no prototype shortcuts left in merged code. If something is deliberately deferred, open an issue and reference it in a `// DEFERRED(#123):` comment.

## 5b. Coding conventions

- **Rust:** edition 2021+, `#![forbid(unsafe_code)]` in all crates except `at-raw`, `at-gpu` (only if required), `at-ffi`. Every `unsafe` block has a `// SAFETY:` comment. Errors via `thiserror`; `anyhow` only in binaries. `tracing` for logs. f32 internally; document every constant with its origin.
- **TypeScript:** strict mode, no `any`, state in Zustand, UI components in `apps/desktop/src/components`, no image math in TS.
- **Kotlin:** coroutines + Flow, no engine calls on the main thread, ktlint.
- **Python:** 3.11+, `ruff`, `pytest`, type hints, configs in YAML (OmegaConf/Hydra), seeds fixed and logged.
- **Commits:** Conventional Commits; small, reviewable; one concern per PR.
- **Versions:** pin toolchains and crate versions at project start by checking current stable releases; record them in `docs/adr/0000-toolchain-pins.md`. Do not rely on version numbers written from memory in these docs.

## 6b. Decide vs. ask

**Decide yourself:** internal API shape within docs/02, file organization, test design, constant tuning inside the stated ranges, library choice among those already approved in docs/01.
**Ask the human:** changing a stack decision, adding a dependency with a new license type, anything touching the legal rules, product naming, telemetry scope, pricing, training-data sourcing, signing certificates, store accounts.
When you deviate from a spec, write an ADR in `docs/adr/NNNN-title.md` (context, decision, consequences) in the same PR.

## 7. Definition of done (every task)

- [ ] Acceptance criteria in `docs/12-ROADMAP.md` for the task are met and checked off
- [ ] `just ci` passes locally
- [ ] New/changed pixel output → `PIPELINE_VERSION` bumped, goldens regenerated and eyeballed
- [ ] Benchmarks within budget (docs/09 §6) or regression explained
- [ ] Docs updated (spec + CHANGELOG.md)
- [ ] No new license issues (`just deny`), `THIRD_PARTY_NOTICES.md` regenerated if deps changed

## 8. Performance budgets (hard gates)

| Metric | Target |
|---|---|
| Preview re-render after slider change (2048 px long side, mid-range GPU) | ≤ 33 ms |
| ParamNet inference | ≤ 30 ms mid-range Android CPU, ≤ 10 ms desktop |
| Auto suggestion end-to-end (RAW decode half-size → suggestion) | ≤ 1.5 s desktop, ≤ 3 s mid-range phone |
| Full-res export 24 MP | ≤ 4 s desktop GPU, ≤ 10 s mid-range phone |
| Peak memory at 45 MP | ≤ 1.2 GB desktop, ≤ 600 MB phone (tile the pipeline) |
| Installer size (Windows) | ≤ 60 MB; Android APK/AAB download ≤ 45 MB |

## 9. Common failure modes to avoid

- Applying a filmic tone curve to an already display-referred JPEG (double tone-mapping). Use the source-kind branch in docs/03 §3.
- Doing sharpening/denoise at different pixel scales in preview vs export.
- Per-channel tone curves causing hue shifts; use luminance-ratio preserving application (docs/03 §6).
- Training the model on images rendered with a different pipeline version than shipping.
- Letting UI code own state that belongs in the sidecar/engine.
- Un-fuzzed decoders, un-signed installers, un-pinned dependencies.
