# 03 — Image Pipeline Specification

Every constant below is an **initial value**, to be tuned on the dev corpus through the benchmark harness (docs/09). Tune inside the stated ranges without asking; log the change in the PR and bump `PIPELINE_VERSION`.

## 1. Color foundations

- **Working space:** linear Rec.2020, D65, f32, scene-referred (values may exceed 1.0 and, transiently, go below 0).
- **Primaries (xy):** R (0.708, 0.292), G (0.170, 0.797), B (0.131, 0.046); white D65 (0.3127, 0.3290). Compute RGB→XYZ from primaries and white in `at-color` (do not hand-type matrices); unit-test against known values (e.g. Rec.2020 Y row ≈ 0.2627, 0.6780, 0.0593).
- **Luminance coefficients (Rec.2020):** `Y = 0.2627 R + 0.6780 G + 0.0593 B`.
- **OKLab (Ottosson):** XYZ(D65) → LMS via M1, cube root, → Lab via M2. Implement from the published definition; tests: white → L=1, a=b=0; round-trip error < 1e-5; sRGB red/green/blue match reference values.
- **OKLCH:** `C = sqrt(a²+b²)`, `h = atan2(b, a)`.
- **Output transforms:** sRGB OETF (piecewise), Display P3 (primaries-derived, same OETF). Embedded ICC via the matrix/TRC reader in `at-io` (ADR 0004).
- **Gamut mapping:** after all adjustments, map out-of-gamut colors to the output gamut by **reducing OKLCH chroma at constant L and h** (binary search, ≤ 12 iterations; GPU: fixed 8 iterations + clamp). No per-channel hard clipping except as the last resort.

## 2. Scale independence

Define the **reference long side** `L_ref = 6000 px`. For any spatial parameter in reference-px, `r_px = r_ref * (long_side_of_current_image / L_ref)`. Preview and export therefore agree. Minimum effective radius 0.5 px. Noise estimation and blur estimation run on a fixed-size analysis proxy (long side 1024) to be scale-invariant.

## 3. Entry paths

### 3.1 RAW path (`source_kind = Raw`)
`LibRawBackend` produces **scene-linear Rec.2020 16-bit→f32**, with:
```
output_bps=16, output_color=8 (Rec.2020), gamm={1,1} (linear), no_auto_bright=1,
use_camera_wb=1, use_auto_wb=0, use_camera_matrix=1, user_qual=11 (DHT),
highlight=0 (clip; our own highlight handling), adjust_maximum_thr=0, fbdd_noiserd=0,
half_size=1 for preview/analysis, 0 for export
```
(Verify field names against the pinned LibRaw version.) Normalize so that the camera's white level → 1.0 *before* WB scaling decisions; record `exposure_baseline_ev` (the exposure scale LibRaw applied) in `ImageMeta`.
`NativeBackend` (Phase 7) must reproduce this to within ΔE00 mean < 0.5, p99 < 2.0 on the corpus before it may ship.

### 3.2 Display-referred path (`source_kind = DisplayReferred`: JPEG/PNG/HEIC/phone output)
1. Decode, apply embedded ICC (or assume sRGB) → linear Rec.2020 via inverse EOTF. Profiles without a 3×3 matrix and per-channel curves are a typed error (ADR 0004).
2. Mark `source_kind = DisplayReferred`.
3. Behavior differences: **base render curve = identity** (already tone-mapped); exposure range limited to [-3, +3]; highlight recovery limited (clipped data is unrecoverable — never invent detail); denoise/sharpen defaults lower (already processed); ML uses `paramnet_jpeg`.
4. Skipping the base curve is what prevents double tone-mapping.

## 4. Stage order (fixed)

```
A  Decode → scene-linear (or inverse-EOTF)
B  Pre-ops (linear):   B1 Denoise   B2 Fine white balance   B3 Exposure
C  Tone:               C1 Highlights/Shadows (local)   C2 Whites/Blacks   C3 Contrast   C4 Base curve + Look
D  Color:              D1 Vibrance/Saturation (OKLCH)
E  Detail:             E1 Clarity   E2 Dehaze (Phase 5)   E3 Sharpen
F  Output:             F1 Resize (export)   F2 Output sharpen   F3 Gamut map + OETF   F4 Dither + quantize   F5 Metadata/ICC
```
Global pre-pass (before B): analysis stats, histogram, noise σ, base layer (1/4 res guided-filter of log-luminance), WB estimate inputs. Cached per proxy.

## 5. Stage specs

### B1 Denoise (`nr_luma`, `nr_chroma`)
- Domain: operate in **sqrt domain** (`y = sqrt(max(x,0))`) to approximately stabilize shot-noise variance; return with `x = y²`.
- Opponent transform: `Yo = 0.2627R+0.678G+0.0593B` (luma), `Cb = B−Yo`, `Cr = R−Yo` (in sqrt domain).
- **Noise estimate σ:** from analysis proxy, finest-scale wavelet (Haar) HH band, `σ = median(|HH|)/0.6745` computed on flat-ish regions (exclude top 30% gradient magnitude). If metadata ISO available, blend with ISO prior table (starting table: σ_sqrt ≈ 0.004·sqrt(ISO/100), tune).
- **Luma:** à-trous (B3-spline) wavelet decomposition, 4 levels; soft-threshold `T_l = k_l · σ · (nr_luma/100)` with `k = [2.0, 1.5, 1.0, 0.6]`; protect edges by scaling T with `1/(1+ (|detail|/(3σ))²)`.
- **Chroma:** downscale Cb/Cr by 2 (area), guided filter (guide = luma, radius 4 px@ref, ε = (σ·(1+3·nr_chroma/100))²), upscale; blend by `nr_chroma/100`.
- Default strengths come from noise σ (rule: `nr_luma = clamp(40·σ/σ_ref, 0, 60)`, `nr_chroma = clamp(60·σ/σ_ref, 10, 80)`), then ML may adjust.
- Tile halo for wavelets: 64 px at 4 levels (support 2^4·4).

### B2 Fine white balance (`temperature`, `tint`)
- Camera WB is already applied by LibRaw (as-shot) or the suggestion uses the estimate (docs/04 §3), realized as a **delta** relative to as-shot.
- `temperature` ∈ [−100,100] ↔ ±60 mired along the Planckian locus; `tint` ∈ [−100,100] ↔ ±0.02 Δuv perpendicular (CIE 1960). Convert the shift to a **Bradford chromatic adaptation** in XYZ(D65) then back to Rec.2020 (one 3×3 matrix, composed per frame). Calibrate scale constants for perceptual slider linearity.
- Neutral (0,0) must be exact identity (test).

### B3 Exposure (`exposure_ev`)
`RGB *= 2^exposure_ev` in linear. No clipping at this stage.

### C1 Highlights / Shadows (local tone, base/detail)
1. `ℓ = log2(max(Y, 1e-6))`; base `B = GF(ℓ)` from the global pre-pass (guided filter, self-guided, radius `0.012·long_side`, ε = 0.04² in log2 units, computed at 1/4 res and upsampled with edge-aware joint upsampling).
2. Detail `D = ℓ − B`.
3. Shadow weight `w_s = 1 − smoothstep(log2(0.02), log2(0.30), B)`; highlight weight `w_h = smoothstep(log2(0.35), log2(2.0), B)`.
4. `B' = B + (shadows/100)·2.0·w_s + (highlights/100)·2.0·w_h` (EV units, so ±100 ≈ ±2 EV at full weight; sign: shadows + lifts, highlights − darkens).
5. `Y' = 2^(B' + D)` (detail preserved 1:1; an optional `detail_gain` knob defaults to 1).
6. Apply to RGB by **ratio** `RGB *= Y'/Y`, then chroma compensation: for lifted shadows, scale chroma in OKLCH by `1 + 0.15·(shadows/100)·w_s` to avoid washed-out look.
7. Halo guard: clamp `|B' − B| ≤ 3 EV`.
8. Zero sliders ⇒ identity within 1e-6.

### C2 Whites / Blacks
`bp = −0.02·(blacks/100)`, `wp = 1 − 0.25·(whites/100)`; `x' = (x − bp)/(wp − bp)` on linear luminance ratio (same ratio-application as C1). Positive blacks lift (bp negative), positive whites brighten (wp < 1). Ensure `wp − bp ≥ 0.4`.

### C3 Contrast
Pivot `p = 0.18` (scene-linear mid gray) for RAW path; for display-referred use pivot at linear value of sRGB 0.5. `Y' = p·(Y/p)^γ`, `γ = 1 + 0.5·(contrast/100)`; ratio-apply. Differentiable, monotonic, invertible; shoulder/toe handled by C4.

### C4 Base render curve + Look
- RAW path: apply **luminance-based filmic curve** then hue-preserving ratio application. Initial curve: Narkowicz ACES fit `f(x) = (x(2.51x+0.03)) / (x(2.43x+0.59)+0.14)` applied to `Y·k_exposure` where `k_exposure` is chosen so scene 0.18 → display mid-gray ≈ 0.46 ± 0.04 after sRGB OETF. Final shipping curve = **fitted LUT** from Phase 5 (1D, 4096 entries, monotonic, f32) — keep the parametric one as fallback.
- Highlight desaturation: blend 25% toward per-channel application above Y' > 0.8 to avoid neon highlights (tune).
- Display-referred path: identity.
- **Look:** optional 3D LUT (33³, tetrahedral interpolation, input = sRGB-encoded display values) blended by `look_strength`. Default look "natural" = identity LUT or the fitted look (docs §9).

### D1 Vibrance / Saturation (OKLCH)
- Convert to OKLCH (lightness preserved).
- Saturation: `C' = C·(1 + saturation/100)` (negative reaches 0 at −100).
- Vibrance: `C' = C·(1 + (vibrance/100)·(1 − C/C_max(L,h))² · g_skin(h))` where `C_max(L,h)` = max in-gamut chroma for output gamut (LUT, 64×64×… precomputed), `g_skin(h)` = 0.5 in the skin hue band (center ≈ 50–60°, half-width ≈ 25°, to be calibrated on a diverse skin-tone set) and 1 elsewhere. Smooth transitions.
- Gamut-map at the end of the chain (F3), not here.

### E1 Clarity
Large-radius local contrast on display-referred luminance: `Yd' = Yd + (clarity/100)·0.6·(Yd − GF_large(Yd))·mask`, `GF_large` radius `0.02·long_side`, mask suppresses shadows/highlights extremes (`4·Yd·(1−Yd)` clamped) and halos clamped to ±12% of local range. Evaluated alternative: CLAHE on L only (clip 2.0, 8×8) — rejected as default (noise amplification, tile artifacts).

### E2 Dehaze (Phase 5)
Dark-channel-prior transmission estimate on the 1/4 res proxy, refined by guided filter, `J = (I − A)/max(t, 0.2)^k + A`, `k = dehaze/100`. Default 0 and hidden until implemented.

### E3 Sharpen (`sharpen_amount`, `sharpen_radius`, `sharpen_detail`)
- Operates on display-referred luminance (OETF-encoded Y), chroma untouched.
- **Two separate stages (decision 2026-12-14):**
  1. **Capture-sharpening baseline — fixed, internal, always on.** Its strength
     comes from the blur score (docs/04 §5) and the demosaic backend (LibRaw DHT
     output needs ≈ amount 40–60 at radius 0.8–1.0 ref-px; tune). It is **not**
     a slider and **not** the neutral default of `sharpen_amount`: the user
     cannot turn it off, and a neutral edit still reproduces the base render
     (docs/09 §5 item 1).
  2. **User sharpening — the slider.** Applied on top of the baseline, so
     `sharpen_amount = 0` means "add nothing", which is the identity for this
     stage. `Adjustments::default()` therefore has `sharpen_amount = 0`
     (docs/02 §4, `docs/adr/0001-parameter-order.md`).
- Unsharp mask: `Y' = Y + a·(Y − G_σ(Y))`, `σ = sharpen_radius·scale` (reference-px), `a = sharpen_amount/100`.
- **Masking by edges and noise:** mask `m = smoothstep(t0, t1, |∇Y|_σ)` where thresholds scale with noise σ and `sharpen_detail`; flat regions (below noise floor) receive no sharpening.
- **Overshoot clamp:** `Y'` limited to `[local_min − 0.1·range, local_max + 0.1·range]` over a 3×3 neighborhood to prevent halos.

### F1–F5 Output
- **Resize (export only):** Lanczos3 (or Mitchell for downscale > 2×) in linear light on tiles via `fast_image_resize`; output sharpening afterwards with `radius = 0.6 px·output_scale_factor_clamped`, amount by medium (screen/print) preset.
- **Gamut map + OETF:** as §1.
- **Dither:** blue-noise (64×64 texture, tiled) before 8-bit quantization; none for 16-bit.
- **Metadata:** preserve EXIF (strip GPS if option set), orientation normalized (rotate pixels and set orientation=1), embed ICC. Write `Software` tag as product name.

## 6. Hue-preserving tone application (rule used by C1–C4)

For a luminance mapping `Y → Y'`: `RGB' = RGB · (Y'/max(Y, ε))`, `ε = 1e-6`. After the chain, values > 1 are handled by gamut mapping (F3) preserving hue. Avoid per-channel curves except the highlight desaturation blend in C4.

## 7. Numerical rules

- f32 everywhere; clamp negatives only where a log/pow needs it; never `NaN`/`Inf` — a debug assertion pass in CI checks every stage output with random + extreme inputs.
- Use `max(x, 1e-6)` inside logs and pow bases. Document every epsilon.
- GPU: no reliance on denormals; avoid `pow` with negative base; test on DX12 + Vulkan (lavapipe + hardware).

## 8. Stage contracts (for tests)

| Stage | Identity condition | Monotonic? | Invertible? |
|---|---|---|---|
| B2 | temp=tint=0 | n/a | yes (matrix) |
| B3 | ev=0 | yes | yes |
| C1 | shadows=highlights=0 | yes in Y for fixed detail | no |
| C2 | blacks=whites=0 | yes | yes |
| C3 | contrast=0 | yes | yes |
| C4 | display-referred or `look_strength=0` and curve disabled | yes (assert) | no |
| D1 | sat=vib=0 | n/a | no |

Property tests assert these (docs/09).

## 9. Looks (our own camera-style renderings)

Goal: a "natural" rendering in the spirit of good in-camera JPEGs, **fitted from our own photographs**, with neutral names ("Natural", "Vivid", "Soft", "Mono").
Process (tool: `tools/fit_look.py`, Phase 5):
1. Collect paired data **you own**: RAW + the camera's own JPEG of the same frame (≥ 300 frames, varied scenes/lighting).
2. Render the RAW through our pipeline with neutral adjustments and `look=identity` (display-referred, aligned to the JPEG).
3. Fit: (a) 1D luminance curve (monotone, isotonic regression on binned pairs), (b) 3×3 matrix in linear space by least squares, (c) residual 33³ LUT by regularized least squares (smoothness + identity prior), constrained to be monotone along gray axis.
4. Validate: mean ΔE00 to camera JPEG ≤ 3, p95 ≤ 8 on a held-out set; no banding on gradient test patches.
5. Output `.cube` + metadata JSON (provenance: own capture dates, count, tool version).
6. **Do not ship or embed any vendor profile/Picture Control file.** Reading a user's own file's metadata is allowed; redistributing vendor assets is not.
