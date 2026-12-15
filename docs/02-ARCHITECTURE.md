# 02 — Architecture

## 1. Crate map

```
libraw-sys        builds and links the pinned LibRaw submodule + a narrow C shim (no bindgen; docs/adr/0003)
at-types          Adjustments, ranges, ImageMeta, errors, PIPELINE_VERSION, IDs (no deps except serde)
at-color          primaries→matrices, OKLab/OKLCH, transfer functions (sRGB, PQ later), gamut mapping, Bradford adaptation
at-io             encode/decode, ICC matrix/TRC reader (ADR 0004), sidecar
at-raw            RawBackend trait; LibRawBackend (libraw-sys + safe wrapper); NativeBackend (Phase 7)
at-io             JPEG/PNG/TIFF/WebP/HEIC(platform) decode+encode, metadata/ICC preservation, sidecar read/write
at-analysis       histograms, stats, metering, WB estimate, blur/noise estimate, classical auto → Suggestion
at-pipeline-ref   CPU reference implementation of every stage (rayon, f32). Oracle + fallback
at-gpu            wgpu device mgmt, WGSL shaders, tiling scheduler, buffer pools
at-ml             Predictor trait; OrtPredictor; TractPredictor; feature extraction; personalization head
at-engine         PUBLIC API: Engine, Session, caches, edit state machine, export; the only crate UIs use
at-ffi            UniFFI interface definitions (UDL or proc-macros) over at-engine
at-cli            `autotone` CLI: auto, analyze, render, export, benchmark, golden, dump-meta
```

Dependency direction (no cycles): `types ← color ← {raw, io, analysis, pipeline-ref, gpu, ml} ← engine ← {ffi, cli, desktop}`.

## 2. Data flow

```
file ─► at-io/at-raw ─► DecodedImage{ pixels(linear Rec.2020 f32 or display-referred), ImageMeta }
                │
                ├─► Proxy pyramid (1/1, 1/2, 1/4 … ≤2048 preview) cached
                │
                ├─► Global pre-pass (once per image/proxy):  stats, histogram, noise σ, base layer @1/4 res
                │
 Suggestion ◄── at-analysis (classical) + at-ml (ParamNet) ──► Adjustments
                │
 Adjustments ──► Pipeline (GPU or CPU ref) ──► Frame (preview) / Tiles (export) ──► encode ──► file + sidecar
```

### Stage caching

The pipeline is a fixed chain; each stage output is cached keyed by `hash(upstream params + stage params + pipeline_version + proxy level)`. A slider change re-runs only that stage and downstream stages. Cache is LRU with a byte budget (default 512 MB desktop, 192 MB mobile).

## 3. Public API (Rust, `at-engine`)

```rust
pub const PIPELINE_VERSION: &str = "1.0.0";

pub struct Engine { /* gpu ctx, predictor(s), caches, config */ }

pub struct EngineConfig {
    pub backend_pref: BackendPref,       // Auto | GpuOnly | CpuOnly
    pub model_dir: PathBuf,              // paramnet_raw.onnx, paramnet_jpeg.onnx, manifest.json
    pub cache_bytes: usize,
    pub telemetry: TelemetryConfig,      // opt-in flags only
    pub decoder_sandbox: bool,           // desktop: decode RAW in child process
}

impl Engine {
    pub fn new(cfg: EngineConfig) -> Result<Self, EngineError>;
    pub fn open(&self, src: ImageSource) -> Result<Session, EngineError>;   // fast: half-size decode + proxy
    pub fn capabilities(&self) -> Capabilities;                            // gpu adapter, models, limits
}

pub struct Session { /* decoded image, proxies, stats, edit state */ }

impl Session {
    pub fn meta(&self) -> &ImageMeta;
    pub fn analysis(&self) -> &Analysis;                                   // histogram, clipping %, noise σ, blur score, key
    pub fn suggest(&self, opts: SuggestOptions) -> Result<Suggestion, EngineError>;
    pub fn state(&self) -> &EditState;                                     // adjustments + per-param AutoState
    pub fn apply_action(&mut self, a: EditAction) -> EditState;            // SetParam, ResetParam, ApplySuggestion, SetAutoStrength, SetLook, Undo, Redo
    pub fn render_preview(&self, req: PreviewRequest, cancel: &CancelToken) -> Result<Frame, EngineError>;
    pub fn export(&self, opts: ExportOptions, progress: &dyn Progress, cancel: &CancelToken) -> Result<ExportReport, EngineError>;
    pub fn sidecar(&self) -> Sidecar;                                      // serialize edits
    pub fn load_sidecar(&mut self, s: Sidecar) -> Result<(), EngineError>;
}

pub struct Suggestion {
    pub adjustments: Adjustments,
    pub confidence: PerParam<f32>,          // 0..1
    pub source: SuggestionSource,           // Classical | Ml{model_id, sha256} | Hybrid
    pub explanations: Vec<Explanation>,     // human strings: "Underexposed by ~1.2 EV"
    pub diagnostics: Diagnostics,           // raw numbers for debugging, never shown by default
}
```

Rules:
- All public functions are panic-free (`catch_unwind` at FFI boundary as last resort), return typed errors.
- `render_preview` is cancellable and **latest-wins**: the UI layer coalesces slider events; the engine drops superseded jobs.
- `Frame { width, height, format: Rgba8|Rgba16, color_space, bytes }`.

## 4. Core data types (`at-types`)

```rust
pub struct Adjustments {
    // Light
    pub exposure_ev: f32,     // [-5, 5]
    pub contrast: f32,        // [-100, 100]
    pub highlights: f32,      // [-100, 100]  (- recovers)
    pub shadows: f32,         // [-100, 100]  (+ lifts)
    pub whites: f32,          // [-100, 100]
    pub blacks: f32,          // [-100, 100]
    // Color
    pub temperature: f32,     // [-100, 100]  (+ warmer)
    pub tint: f32,            // [-100, 100]  (+ magenta)
    pub vibrance: f32,        // [-100, 100]
    pub saturation: f32,      // [-100, 100]
    // Detail
    pub clarity: f32,         // [-100, 100]
    pub dehaze: f32,          // [-100, 100]  (Phase 5; ignored before)
    pub sharpen_amount: f32,  // [0, 150]
    pub sharpen_radius: f32,  // [0.3, 3.0] reference-px
    pub sharpen_detail: f32,  // [0, 100]  (edge/noise masking)
    pub nr_luma: f32,         // [0, 100]
    pub nr_chroma: f32,       // [0, 100]
    // Look
    pub look_id: LookId,      // "natural" default
    pub look_strength: f32,   // [0, 1]
}

/// Crop and rotation — a separate type the edit state carries alongside
/// `Adjustments`, because the sidecar keeps `crop` at the top level (§10).
pub struct Geometry {
    pub crop: Crop,           // none / normalized rect
    pub rotate: f32,          // [-5, 5] degrees
}
```
- The sketch is grouped by category for readability; **`PARAM_ORDER` below is
  the authoritative field order**, and `Adjustments`' declaration matches it.
- Defaults = neutral (0 for every light/colour/detail slider, `sharpen_amount`
  0, `sharpen_radius` 0.8, `sharpen_detail` 50, `look_id` natural,
  `look_strength` 1; `Geometry` default = no crop, `rotate` 0).
  `sharpen_amount` 0 means "add nothing": the pipeline always runs a fixed
  internal capture-sharpening baseline stage derived from the blur score
  (docs/03 §E3, docs/04 §5) and the slider is applied **on top of** it. See
  `docs/adr/0001-parameter-order.md`.
- `Adjustments::clamp()` and `Geometry::clamp()` enforce ranges;
  `to_normalized() -> [f32; N]` maps to
  [-1,1] for ML (exact order fixed in `PARAM_ORDER`, shared with Python via
  generated JSON). Normalization is **anchored at neutral**: neutral always maps
  to `0`, so a neutral edit is the ML zero vector. One-sided ranges (where
  neutral sits on a bound) occupy only the half of `[-1,1]` that exists.

### `PARAM_ORDER` and `ML_OUTPUT_PARAMS` (the Rust↔Python contract)

`PARAM_ORDER` is **17 entries** — every continuous slider scalar in
`Adjustments`, in this exact order. Index `i` is the index in
`to_normalized()`, in `PARAM_RANGES` and in `param_order.json`:

1. `exposure_ev` 2. `temperature` 3. `tint` 4. `contrast` 5. `highlights`
6. `shadows` 7. `whites` 8. `blacks` 9. `vibrance` 10. `saturation`
11. `clarity` 12. `dehaze` 13. `sharpen_amount` 14. `sharpen_radius`
15. `sharpen_detail` 16. `nr_luma` 17. `nr_chroma`

Excluded, and therefore **not** in the ML vector: `look_id` (enum),
`look_strength` (look system, not an ML target), and `crop`/`rotate` — which
are not even in `Adjustments`, living in `Geometry` instead (see above).

`ML_OUTPUT_PARAMS` is **10 entries**, a subset of `PARAM_ORDER` by name, with
`ML_OUTPUT_PARAM_INDICES` giving their positions: `exposure_ev`, `temperature`,
`tint`, `contrast`, `highlights`, `shadows`, `whites`, `blacks`, `vibrance`,
`saturation` (indices 0..9). Sharpen and noise are absent because the
differentiable renderer does not cover them (docs/05 §4).

Rust is the single source of truth: `crates/at-types/param_order.json` is
generated from these constants by `just gen-params` and a test fails if it
drifts. Python reads that same file. Reordering or renaming an entry bumps the
ML model `MAJOR` version (docs/05 §10). See `docs/adr/0001-parameter-order.md`.

- `ImageMeta`: make/model (string, internal only), iso, exposure_time, f_number, focal_length, orientation, source_kind (`Raw | DisplayReferred`), color_space_in, as_shot_wb, black/white levels, cfa pattern, dimensions, capture datetime (never logged). Its hand-written `Debug` redacts make, model and datetime so none of them can reach a log.
- `Geometry`: `crop` (normalized rect or none) and `rotate` (±5°), clamped by
  `Geometry::sanitize`/`clamp`. The edit state holds one `Adjustments` **and**
  one `Geometry`; the sidecar serializes `crop` at the top level (§10), never
  inside `adjustments`.

## 5. Edit state machine (`at-engine::ui_state`)

Per parameter: `AutoState = Auto | Overridden | Locked`.
- `ApplySuggestion` → all unlocked params become `Auto` with suggested values (scaled by `auto_strength`).
- `SetParam(p, v)` → `Overridden`.
- `ResetParam(p)` → `Auto` (suggested value) or neutral in Manual mode.
- `Lock(p)` → value frozen; ignored by `Re-suggest`.
- `SetAutoStrength(s)` → value = neutral + s·(suggested − neutral) for all `Auto` params only (s in 0..1.5).
- Geometry is not part of `AutoState`: `SetCrop` / `SetRotate` write the
  `Geometry` directly and are their own undo entries; `Reset all` clears both
  `Adjustments` and `Geometry`.
- Undo/redo: command stack of `EditAction`s, 200 deep; coalesce slider drags into one entry on release.

## 6. Threading

| Thread | Responsibility |
|---|---|
| UI | Input only; never calls engine synchronously for heavy work |
| Engine worker (1) | Serialized session mutations, scheduling |
| Render worker | Preview jobs (GPU submit), latest-wins queue |
| Decode pool | File decode, proxy build (rayon) |
| Export worker | Tiled full-res export, progress events |
| ML worker | Inference (ORT intra-op threads ≤ 2 on mobile) |

GPU device is owned by one thread; other threads send commands. No lock held across GPU submit.

## 7. Tiling (export and large previews)

- Tile size ≤ 2048×2048 *including* halo; halo = 128 px at full-res for local ops.
- Ops with larger support use the **global pre-pass at 1/4 resolution** (guided filter base layer, clarity base, noise σ, WB stats) and sample it bilinearly in tile shaders, so tiles stay independent and seams are impossible.
- Overlap blending is not required because tiles write only their core region.
- Peak GPU memory ≤ 4 live tile buffers.

## 8. Error model

`EngineError` variants: `Io`, `UnsupportedFormat{reason}`, `Corrupt`, `Gpu(DeviceLost|OutOfMemory|Unsupported)`, `Model(Missing|Integrity|Runtime)`, `Cancelled`, `Internal`. On `DeviceLost` the engine rebuilds the device once and retries; on repeated failure it falls back to CPU reference and flags `Capabilities.degraded = true`.

## 9. Models & assets

`model_dir/manifest.json`:
```json
{ "schema": 1, "models": [
  { "id": "paramnet_raw", "version": "1.0.0", "file": "paramnet_raw.onnx", "sha256": "…", "input": "see docs/05", "pipeline_version": "1.0.0" },
  { "id": "paramnet_jpeg", "version": "1.0.0", "file": "paramnet_jpeg.onnx", "sha256": "…", "pipeline_version": "1.0.0" } ] }
```
Loader verifies sha256 and that `pipeline_version` matches the engine major version; mismatch ⇒ ML disabled, classical auto only, with a visible diagnostic (never a crash).
Optional signed OTA model updates (Ed25519 signature over the manifest) — Phase 8.

## 10. Sidecar schema (`*.atedit.json`)

```json
{
  "schema": 1,
  "pipeline_version": "1.0.0",
  "source": { "filename": "DSC_0001.NEF", "size": 25123456, "sha256_head_1mb": "…" },
  "mode": "semi",
  "auto_strength": 1.0,
  "adjustments": { "exposure_ev": 0.35, "contrast": 12, "...": 0 },
  "param_state": { "exposure_ev": "auto", "contrast": "overridden", "shadows": "locked" },
  "suggestion": { "source": "ml", "model_id": "paramnet_raw", "model_version": "1.0.0",
                  "adjustments": { "exposure_ev": 0.4 } },
  "look": { "id": "natural", "strength": 1.0 },
  "crop": null,
  "updated_at": "2026-01-01T12:00:00Z"
}
```
Migration: `schema` bump ⇒ migration function + test with old fixtures. `pipeline_version` older than engine ⇒ render with the stored version's compatibility shim if available, otherwise render with current and show "rendering updated" badge.

## 11. FFI surface (UniFFI)

Expose: `Engine`, `Session` (objects), `Adjustments`, `EditAction`, `EditState`, `Suggestion`, `ExportOptions`, enums, and callback interfaces `ProgressListener` and `FrameListener`. Frames returned as `Vec<u8>` initially (copy); optimize with shared buffers after profiling (ADR required). All calls are non-blocking from UI perspective: platform layer calls them on a background dispatcher.

## 12. Observability

`tracing` spans per stage with durations; in debug builds, a stage timing HUD; in release, spans are dropped unless the user opts into diagnostics. Never log filenames, GPS or pixel data.
