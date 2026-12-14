---
name: Image Reviewer
description: Render golden images and diffs, and visually review them for regressions (halos, banding, color shifts, clipping, hue drift). Use when "just golden" is mentioned, when PIPELINE_VERSION changes, when a tone/color/detail stage changes, or when asked to look at output images.
---

# Image Reviewer

Golden tests are tolerance-based: `just golden` (harness per `docs/09-TESTING-BENCHMARKS.md`). Numeric tolerance alone does not catch visible artifacts.

## Workflow

1. Run `just golden`. Report pass/fail counts and every failing image with its diff metric.
2. For changed or failing images, render side-by-side: original | previous golden | new output | amplified diff.
   - Find the golden and diff output directories from the golden harness config (see `justfile` and the golden test crate).
   - If no diff viewer exists, write the four PNGs to `target/golden-review/<task-id>/` so a human can open them.
3. Inspect for the artifact classes that matter to this pipeline:
   - **Halos** around high-contrast edges (local contrast / clarity / sharpen radius wrong or scale-dependent).
   - **Banding** in smooth gradients (quantization, 8-bit intermediate, tone curve).
   - **Color shifts / hue drift** (per-channel curves instead of luminance-ratio-preserving application, `docs/03` §6).
   - **Double tone-mapping** on display-referred JPEG (`docs/03` §3 source-kind branch): neutral JPEG must stay within dE00 <= 0.5.
   - **Clipping** in highlights/shadows, magenta or green cast in near-white, desaturated skies.
   - **Scale mismatch** between preview and export (sharpen/denoise radius applied at different pixel scales).
4. Check the neutral case explicitly: adjustments at neutral must reproduce the input (identity at neutral is a hard invariant).
5. If pixels changed: confirm `PIPELINE_VERSION` was bumped in the same change and goldens were regenerated, not edited by hand.

## Report

Pass/fail summary, list of visibly changed images with the artifact class found (or "no visible change"), the paths to the rendered side-by-sides, and a verdict: acceptable / needs fix / needs human eyeball.
