# 00 — Project Overview

## 1. Vision

Give anyone a one-tap "make this photo look right" button that is **fast, explainable and adjustable**, on Windows and mobile, with a quality bar close to the in-camera rendering of a good mirrorless body, without depending on any camera vendor's code.

## 2. Goals

| # | Goal | Measure |
|---|---|---|
| G1 | Automatic correction of exposure, WB, contrast, highlights/shadows, vibrance/saturation, noise, sharpness | Beats classical baseline on ΔE00 and blind A/B (docs/05 §9) |
| G2 | Semi-auto: suggestion → sliders → user overrides, non-destructive | Every parameter individually overridable and resettable |
| G3 | Same result everywhere | Preview == export (within tolerance); Windows == Android (within tolerance) |
| G4 | Real-time feel | Budgets in CLAUDE.md §8 |
| G5 | RAW + JPEG/HEIC support | Matrix of formats in §5 |
| G6 | Fully legal, sellable code base | `just deny` clean; docs/10 followed |
| G7 | Private by default | No pixels leave device without per-image consent |
| G8 | Personalization | Suggestions adapt to the user's edit habits, on-device |

## 3. Non-goals (v1)

- Generative edits, object removal, sky replacement, AI upscaling.
- Local masks / brushes / semantic masks (global adjustments only; architecture must not block them later).
- Cloud sync, accounts, social features.
- Video.
- Emulating or branding any specific camera's "Picture Control/Style". We build our own looks (docs/03 §9).
- Lens correction (distortion/vignetting/CA) — backlog; DNG opcodes handled only if trivial.

## 4. Product shape (assumptions — confirm with the human, change here first)

- **A1.** v1 is a **photo editor** with Auto / Semi-auto / Manual; the **camera module** comes in Phase 6.
- **A2.** Platforms: **Windows 10 22H2+/11 (x64, then ARM64)** and **Android 8.0+ (arm64)**; iOS after Android.
- **A3.** Offline-first, no account required.
- **A4.** Single-image editing first; batch auto-apply in Phase 5.
- **A5.** Non-destructive: originals never modified; edits stored in sidecar JSON.
- **A6.** Distribution: direct download (signed installer) + Microsoft Store optional; Google Play.
- **A7.** Monetization undecided; do not hard-code any licensing logic.

## 4b. Open questions for the human (agent must ask before Phase 2 ends)

1. Final product name and domain.
2. Primary camera brands to optimize for first (affects test corpus; Fujifilm X-Trans needs special care).
3. Is a camera app mandatory for the first public release, or can v1 ship as editor only?
4. Min Android device class to support (affects Vulkan/GPU assumptions).
5. Will training data be self-captured, contracted, or both? Budget for retouchers?
6. Code-signing path (docs/11 §4).
7. Free vs paid; any watermark/limit policy.

## 5. Supported formats

| Format | Read | Write | Notes |
|---|---|---|---|
| NEF, CR2, CR3, ARW, RAF, ORF, RW2, PEF, SRW, DNG | ✅ via LibRaw | — | Test corpus must cover each (docs/09 §3) |
| DNG written by phones (Android DngCreator, iOS ProRAW) | ✅ | — | Includes linear/ProRAW variants |
| JPEG | ✅ | ✅ | `zune-jpeg` decode; `mozjpeg` encode (desktop) / `jpeg-encoder` (mobile) |
| PNG / TIFF 8/16-bit | ✅ | ✅ | 16-bit TIFF export for pro workflows |
| HEIC/HEIF/AVIF | ✅ via **platform decoders** | AVIF/HEIC export later | Avoid bundling HEVC (patents/licensing) |
| WebP | ✅ | ✅ | Optional |

## 6. Modes

| Mode | Behavior |
|---|---|
| **Auto** | Engine computes `Suggestion` (full `Adjustments` + confidence + explanations); applied in one tap with an "Auto strength" slider (0–150%). |
| **Semi-auto** | Sliders initialized from the suggestion, each in state `Auto`, `Overridden` or `Locked`; ghost marker shows the suggested value. |
| **Manual** | All sliders start at neutral; suggestion available as optional action. |

## 7. Success metrics

- Median time from file open to first good-looking preview: ≤ 1.5 s desktop.
- ≥ 60% blind-A/B preference over the classical baseline; ≥ 50% preference vs. a leading consumer "auto" feature on a 200-image test set (measure, do not name competitors in public materials).
- < 1% catastrophic failures (docs/05 §9).
- Crash-free sessions ≥ 99.5%.

## 8. Glossary

- **Scene-linear:** pixel values proportional to scene radiance, no tone curve.
- **Display-referred:** already tone-mapped/encoded for display (JPEG).
- **Working space:** linear Rec.2020, f32, D65.
- **ΔE00:** CIEDE2000 color difference.
- **Suggestion:** engine-proposed `Adjustments` plus metadata.
- **Look:** a tone/color rendering preset (1D curve + optional 3D LUT).
- **Proxy:** downscaled copy used for fast preview.
- **Pipeline version:** semver of pixel-affecting behavior (`PIPELINE_VERSION`).
