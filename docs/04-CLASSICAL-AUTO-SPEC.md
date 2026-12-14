# 04 — Analysis & Classical Auto-Correction Spec

The classical auto is the **always-available baseline**, the **fallback** when ML is disabled or low-confidence, and the **feature extractor** for the ML model. It must be good enough to ship on its own.

## 1. Analysis products (`at-analysis`, computed once per proxy)

Run on the **analysis proxy** (long side 1024, linear Rec.2020, after as-shot WB, before any adjustments):

| Product | Definition |
|---|---|
| `Y` plane | Rec.2020 luminance |
| `hist_log` | 64-bin histogram of `log2(Y)` over [−12, +3], plus percentiles p0.1, p1, p5, p25, p50, p75, p95, p99, p99.5, p99.9 |
| `L_geo` | geometric mean of Y over valid pixels (trim p2..p98) |
| `clip_hi` | fraction of pixels with any channel ≥ 0.99·white level (RAW: use pre-WB raw clipping flag from decoder where available) |
| `clip_lo` | fraction with Y < 2^−9 |
| `key` | Reinhard key `f = (2·log2(L_geo) − log2(L_min) − log2(L_max)) / (log2(L_max) − log2(L_min))` with L_min/L_max = p1/p99.5 |
| `noise_sigma` | docs/03 §B1 estimate (sqrt domain) |
| `blur_score` | §5 |
| `chroma_stats` | mean/p95 OKLCH chroma, skin-hue pixel fraction |
| `color_cast` | mean a,b of near-neutral pixels (gray candidates) |
| `dr_estimate` | `log2(p99.5/p0.5)` |

All outputs are deterministic and unit-tested on synthetic images (flat gray, gradients, checkerboards, clipped, noisy).

## 2. Auto exposure

1. Valid mask: not clipped, `Y > 1e-4`.
2. Metering: `L_geo` with **center-weighted** weights `w = 0.5 + 0.5·exp(−r²/(2·0.35²))` (r normalized from center) — saliency weighting is an ML-era upgrade.
3. Target mid: `a = 0.18 · 4^f` (Reinhard key-adaptive) clamped to **[0.09, 0.36]**.
4. `EV_raw = log2(a / L_geo)`.
5. **Highlight guard:** let `EV_hi = log2(W / p99.5(Y))` where `W` = scene value that the base curve maps to ≈ 0.98 display (≈ 1.6 for the initial curve). Final `EV = min(EV_raw, EV_hi + 0.7)` — the +0.7 margin is where highlight recovery (C1) takes over.
6. Clamp EV to [−2.5, +3.0] (RAW) / [−2.0, +2.0] (display-referred). Dead-band: if `|EV| < 0.1` set 0.
7. Confidence: low when histogram is bimodal with large clipped areas (night with lights, backlit) → blend toward 0 by `1 − confidence`.
8. Explanation string: "Brightened by ~{EV:.1} EV" etc.

## 3. Auto white balance (RAW and JPEG)

1. Candidate gray pixels: not clipped, `Y` in [p10, p90], OKLCH chroma ≤ p60 of chroma distribution (excludes strongly colored objects).
2. **Shades-of-gray (Minkowski p=6)** estimate of illuminant in camera-WB'd linear RGB: `e_c = (mean(R_c^6))^(1/6)`; correction gains `g_c = e_G / e_c`.
3. Convert the correction to (Δmired, Δuv) relative to as-shot; restrict to plausible: |Δmired| ≤ 80, |Δuv| ≤ 0.02 — else blend toward 0.
4. Confidence `= clamp(gray_fraction·4, 0, 1)`; final delta = confidence·delta. When the scene is dominated by one colored surface (grass, sunset) the confidence collapses and as-shot WB is kept.
5. Skin guard: if skin-hue fraction > 5%, nudge toward the estimate that places skin-hue mean in the expected OKLCH hue band (small weight 0.3).
6. Output `temperature`, `tint` via inverse of docs/03 §B2 mapping.

## 4. Auto contrast / tone

Operate on a **simulated display render** (after exposure and base curve, before contrast) so rules see what the user sees:
- Measure `p1_d`, `p99_d`, IQR `q = p75_d − p25_d` on sRGB-encoded luma.
- Black/white: `blacks` so that `p1_d → [0.015, 0.04]`; `whites` so that `p99_d → [0.95, 0.985]`; per-step limited to |value| ≤ 40.
- Contrast: `c = clamp((q_target − q)/q_target, −0.3, 0.6)·100` with `q_target ≈ 0.40` (tune; scene-class-dependent targets arrive with ML).
- Shadows/highlights: if `clip_lo_display > 2%` → `shadows = min(60, 400·(clip_lo_display−0.02))`; if `clip_hi_display > 0.5%` and RAW → `highlights = −min(70, 300·(clip_hi_display−0.005))`.
- Low-key / high-key scene guard: if `key` indicates low-key (f < −0.5) reduce exposure raise and shadow lift by 40%; mirror for high-key.

## 5. Sharpness / blur analysis and auto sharpen

- **Blur score** `S ∈ [0,1]` (1 = sharp) computed on the analysis proxy luma with three cues, combined by fixed weights (0.4, 0.4, 0.2):
  1. Variance of Laplacian normalized by local contrast and noise floor.
  2. Edge width (Marziliano-style): median 10–90% rise distance across strong edges, normalized by image size.
  3. High-frequency energy ratio in the FFT of 4 sampled 256×256 tiles (tile-wise max).
- **Tile map:** 8×8 grid of local sharpness to detect motion/out-of-focus regions; global `S` uses the **top-quartile** tile score (subject-in-focus assumption) to avoid penalizing shallow depth of field.
- **Auto sharpen:** `sharpen_amount = clamp(40 + 80·(1 − S), 20, 120)` reduced by noise: `× 1/(1 + 4·σ/σ_ref)`; `sharpen_radius = 0.8 + 0.8·(1 − S)` (ref-px); `sharpen_detail` raised with noise (40–80).
- Never attempt to "fix" severe blur (S < 0.15): cap amount at 90 and add explanation "Image appears out of focus; sharpening limited".
- Optional (Phase 5): Richardson–Lucy deconvolution with Gaussian PSF (σ from edge-width) for mild motion/defocus, behind a "Deblur (beta)" toggle.

## 6. Auto noise reduction

- From `noise_sigma` per docs/03 §B1 default rule. For high ISO and dark images (L_geo small) raise `nr_chroma` first (cheap and visually safest), `nr_luma` second (cap 60 to avoid plastic look).

## 7. Auto color (vibrance/saturation)

- `chroma_stats.mean` low (<P20 of reference distribution) → `vibrance = +20..+35`; already vivid → 0..+10; high skin fraction → vibrance weight halved, saturation 0.
- Never push saturation above +20 automatically; vibrance cap +40.

## 8. Composition of the Suggestion

```
Suggestion.adjustments = {
  exposure_ev, temperature, tint, blacks, whites, contrast, shadows, highlights,
  vibrance, saturation, clarity(=0 by default, +10 if low local contrast), 
  sharpen_*, nr_*
}
```
- Order of evaluation mirrors the pipeline: WB → Exposure → re-simulate → tone rules → color → detail.
- Each rule returns `(value, confidence, explanation)`. Suggestion confidence per param = rule confidence.
- A global **safety limiter**: if the predicted output would change mean ΔE00 vs the neutral render by > 25 (extreme edit), scale all deltas by 0.5 and flag "Large correction applied".

## 9. Hybrid with ML (when available, docs/05)

`final = conf_ml·ml + (1 − conf_ml)·classical` per parameter, where `conf_ml` derives from ML uncertainty and agreement with classical (if |ml − classical| is large and ML σ is large, prefer classical). Always keep the classical values in `diagnostics` for debugging and for A/B analysis.

## 10. Test plan specifics

- Synthetic: gray cards at known EV offsets (±3 EV) ⇒ EV recovers within ±0.1.
- Color cast synthetic (Planckian illuminants 2500–9000 K applied to a ColorChecker-like patch set) ⇒ residual Δmired ≤ 15 median.
- Blur sweep: Gaussian blur σ=0..4 on sharp image ⇒ `S` monotone decreasing (Spearman ≥ 0.95).
- Noise sweep: add Poisson-Gaussian noise of known parameters ⇒ σ estimate within ±20%.
- Real corpus: no auto result with `clip_hi_display` increase > 1% absolute vs. neutral unless justified.
