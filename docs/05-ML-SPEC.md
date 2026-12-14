# 05 — ML Specification

## 1. Scope

v1 ML = **ParamNet**: a small CNN that predicts the global adjustment parameters (the same sliders as the engine) from a downscaled preview of the image plus metadata. It is trained with an **analysis-by-synthesis** scheme: a differentiable PyTorch renderer mirrors the Rust global ops, so the model learns parameters that make *our* pipeline reproduce expert-quality results.

Out of v1 scope: generative models, per-pixel enhancers, local masks. v2 options: 3D-LUT "look head", low-light module (Zero-DCE-style curves), aesthetic scoring for candidate ranking.

## 2. Two model variants

| Model | Source kind | Notes |
|---|---|---|
| `paramnet_raw` | RAW (scene-linear) | Predicts full parameter set including exposure/WB deltas |
| `paramnet_jpeg` | Display-referred | Narrower ranges, no base-curve assumptions, trained on JPEG-like inputs with compression/processing augmentation |

Selected at runtime by `ImageMeta.source_kind`.

## 3. Input specification

1. **Image tensor:** neutral render (all adjustments 0, `look=identity`, base curve per source kind) resized to **256×256 area-interpolated, aspect ratio preserved with letterbox padding (mean-gray)**, encoded as sRGB, float32 in [0,1], CHW.
2. **Global features (concatenated after backbone pooling):**
   - 64-bin log-luminance histogram (normalized), percentiles (p1…p99.9), clip fractions, `key`, `L_geo` (log2), chroma stats, `color_cast`, `noise_sigma`, `blur_score`.
   - Metadata scalars: ISO (log2/…), exposure time (log2), f-number (log2), focal length (log2), `exposure_baseline_ev`, as-shot WB mired, `source_kind` flag (also selects the model).
3. Feature vector order and normalization constants live in `ml/configs/features.yaml` and are **exported to `model_dir/manifest.json`**; Rust and Python read the same file. Parity tests check feature extraction equality (Rust vs Python reference) to 1e-4.

## 4. Architecture candidates (pick by Pareto on the dev set; start with A)

| ID | Backbone | Params | Note |
|---|---|---|---|
| **A** | Custom 8-layer conv net (depthwise-separable, stride-2 stages 16-32-64-96, GAP) + MLP head | ≈ 0.3 M | Trainable from scratch, no pretrained-weight license risk |
| B | MobileNetV3-Small | ≈ 1.5–2.5 M | Check weight license/provenance; may train from scratch |
| C | EfficientNet-Lite0 | ≈ 4.7 M | Likely too heavy for low-end phones |

Head: `concat(pool(feat), MLP(global_features))` → MLP(256→128) → outputs.
Outputs per parameter `i`: `μ_i` (tanh-scaled to the normalized range [-1,1]) and `logvar_i` (for the uncertainty/confidence, §6). Sharpen/denoise parameters are **not** predicted by ParamNet v1 beyond a small residual on the rule-based values (±15%), because the diff renderer does not cover them.

Size limits: ONNX FP16 ≤ 2 MB; FP32 fallback available; INT8 only if latency demands and parity holds (§8).

## 5. Training data

### 5.1 Principle
Because the shipping product is commercial, **assume every public dataset is research-only until its license is verified in writing** (docs/10 §5). Public sets are for prototyping, baselines and ablations. The shipping model must be trained on data we own or have licensed for commercial model training.

### 5.2 Candidate public sets (prototype only until cleared)
MIT-Adobe FiveK (RAW + 5 experts' retouches), HDR+ burst dataset, PPR10K (portrait retouching), SID (low-light RAW), RAISE (RAW). **Verify each license; do not assume.**

### 5.3 Commercial-safe dataset program (the real plan)
- Capture **5k–20k RAW images** across: brands/sensors (incl. Fujifilm X-Trans and phone DNGs), indoor/outdoor, low light, backlit, high/low key, mixed lighting, night, landscapes, portraits (diverse skin tones and lighting), macro, food, interiors, product, snow/beach, B&W-suited scenes.
- **Contributor agreements:** explicit consent for ML training and derivative models; no minors' identifiable faces without guardian consent; record provenance (photographer, date, device).
- **Retouching targets:** 2–3 professional retouchers following a **written style guide** ("natural, accurate, pleasing"), producing final JPEG/TIFF; contracts assign rights and permit model training. Keep the raw retoucher edit settings if their tool exports them (bonus labels).
- Splits: by **photographer/session**, not by image (avoid leakage): 80/10/10 train/val/test; a frozen **golden test set of 300 images** never used for tuning.
- Dataset manifest (`ml/data/manifest.parquet`): id, path, sha256, source, license, camera, ISO, scene tags, split.
- Storage outside git; DVC or checksummed bucket; encrypted at rest.

### 5.4 Opt-in user contributions (later, Phase 8)
Per-image explicit consent, on-device anonymization (strip EXIF GPS/serials), contributor can revoke; separate legal review required before enabling.

## 6. Label creation: analysis-by-synthesis

**Stage L1 — fit parameters per image (offline):** for each (input RAW, target retouch) pair, optimize the parameter vector `θ` that makes `Render_diff(input, θ)` match the target:
`θ* = argmin L_img(Render_diff(x, θ), t) + λ‖θ_norm‖²` using Adam (200 steps, lr 0.05, multiple restarts from classical suggestion and neutral), with box constraints from `Adjustments` ranges. Keep the best θ* and its residual loss; **discard pairs whose residual ΔE00 > 8** (target not expressible by global sliders, e.g. heavy local edits).
**Stage L2 — distillation/training:** train ParamNet with
`L = L_param(Huber(μ, θ*_norm)) + α·L_img(Render_diff(x, μ), t) + β·L_nll(μ, logvar, θ*_norm)`.
Suggested weights: α = 1.0, β = 0.1, with warm-up of α over the first 5 epochs. Multiple experts ⇒ train on each expert as separate samples with an `expert_id` embedding at train time; **at inference use the "consensus" expert** (mean of θ* across experts, or the style-guide expert for our own data).

## 7. Differentiable renderer (`ml/autotone_ml/ops_torch`)

Implements: exposure, fine WB (Bradford matrix), highlights/shadows (guided filter via box filters, differentiable), whites/blacks, contrast, base curve, vibrance/saturation (OKLCH, differentiable gamut soft-clip), sRGB OETF. It must match the Rust CPU reference:
- **Parity test:** shared fixtures (`tools/parity/fixtures/*.npz`) with input, θ, expected output generated by Rust; PyTorch output must match with max abs error ≤ 2e-3 (display-referred float) and mean ΔE00 ≤ 0.1.
- Non-differentiable stages (denoise, sharpen, clarity, dehaze, look LUT) are excluded from training loss.
- Resolution: train at 256×256 for speed plus a **512×512 fine-tune with random crops** to expose local-tone behavior; scale-dependent radii use the same relative definition (docs/03 §2).

## 8. Losses and metrics

- `L_img = 0.5·L1(OKLab) + 0.3·ΔE00 + 0.2·(1 − MS-SSIM on L)`; optional LPIPS (small weight) for perceptual quality — check LPIPS weights' license.
- Regularizers: parameter L2 prior, penalty on predicted clipping increase (`relu(clip_hi_out − clip_hi_in − 0.01)`), penalty for extreme parameter magnitudes beyond [−0.9, 0.9] normalized.
- **Metrics:** mean/median/p95 ΔE00 vs target, parameter MAE, % catastrophic failures, clipping delta, user-preference A/B (human), latency, memory.

## 9. Evaluation protocol & release gates

Compared on the frozen golden test set:
1. Neutral render (no edit) — baseline 0.
2. Classical auto (docs/04) — baseline 1.
3. ParamNet (alone) and Hybrid (docs/04 §9).

Gates to ship a model version:
- Mean ΔE00 improvement vs classical ≥ **15%**; p95 not worse.
- **Catastrophic failure** (ΔE00 > 20 vs target, or clip_hi increase > 5%, or mean luminance error > 1.5 EV) < **1%**.
- Blind A/B (≥ 10 raters × 200 images, randomized order): ≥ **60%** prefer Hybrid over classical.
- Skin-tone fairness check: per-Monk-scale-bucket (or similar) ΔE00 and exposure error must not differ by more than 10% relative between buckets; document results in `ml/reports/`.
- Latency ≤ budgets (CLAUDE.md §8) on the device lab.
- Exported ONNX matches PyTorch within 1e-3 (FP32) and quantized variant within agreed tolerance on the full test set.

## 10. Augmentation

Train-time only: exposure jitter ±1.5 EV on input *without* changing target (teaches correction), WB jitter ±400 K, random crop/flip (for the 512 stage), synthetic noise (Poisson-Gaussian by ISO), JPEG re-compression/processing for `paramnet_jpeg`, brightness/contrast gamma jitter of the *neutral render* for display-referred training, color-cast injection. Keep augmentations consistent with what the Rust pipeline can reproduce.

## 11. Training infrastructure

- PyTorch 2.x, Lightning or plain loops, mixed precision, seeds fixed, deterministic flags where possible.
- Configs (Hydra/OmegaConf) in `ml/configs/`; every run logs git SHA, data manifest hash, config, seed, metrics, artifacts (MLflow).
- Hardware: any single 12 GB+ GPU; Colab/Kaggle acceptable for FiveK-scale prototypes; cloud GPU for full runs. Estimated training time for ParamNet-A: hours, not days.
- Reproducibility: `just ml-train config=paramnet_raw_a` produces the same metrics ± tolerance.

## 12. Export & packaging

1. `torch.onnx.export` (opset pinned), dynamic batch off, fixed input `[1,3,256,256]` + features `[1,F]`.
2. `onnxsim` simplify; verify with `onnxruntime` vs PyTorch (tolerances above).
3. FP16 conversion; optional static INT8 quantization with calibration set (≥ 500 images) — accept only if metrics hold.
4. ORT **minimal build** with only required operators (for size) generated from the model's operator list; keep a full-ops dev build.
5. Write `manifest.json` entry with sha256 and the `pipeline_version` the model was trained against.
6. Models are versioned `MAJOR.MINOR.PATCH`; MAJOR changes when parameter order/meaning changes.

## 13. Runtime (`at-ml`)

```rust
pub trait Predictor: Send + Sync {
    fn id(&self) -> &str;
    fn predict(&self, input: &PredictInput) -> Result<Prediction, MlError>; // μ, logvar, embedding(64)
}
```
- `OrtPredictor` (default), `TractPredictor` (fallback), `NullPredictor` (ML disabled).
- Inference on the analysis/preview proxy; **timeout 300 ms** — on timeout fall back to classical and log a diagnostic.
- Confidence: `conf_i = exp(−logvar_i/2 · κ)` mapped to [0,1] (κ calibrated on validation so that conf correlates with error; reliability diagram stored in reports).
- Output smoothing: none for stills; for live camera preview an EMA with α = 0.2 and a ±0.1 EV/s rate limiter.

## 14. Personalization (on-device)

- Use the 64-d penultimate **embedding** `e` from ParamNet.
- Store local records `(e, final_adjustments − suggested_adjustments)` for images the user *finished* (exported or explicitly marked done).
- After ≥ 30 records: fit ridge regression `Δθ = W·e + b` (λ chosen by 5-fold CV, per-parameter), apply `θ_pers = θ_ml + s·clip(Δθ, ±limit_i)` with `s = min(1, n/200)` so influence grows slowly; limits per parameter prevent runaway.
- UI: "Personalized suggestions" toggle, "Reset personalization" button, data stored in app-private storage, exportable/deletable.
- Never upload personalization data; never train global models from it without separate consent.

## 15. Safety / failure handling

- If prediction contains NaN/out-of-range ⇒ discard and use classical.
- If `source_kind` unknown or model manifest mismatch ⇒ classical only.
- Model integrity: verify sha256 at load; refuse tampered files.
- Log (opt-in telemetry) only aggregate stats: fallback rate, latency, version — no image data.
