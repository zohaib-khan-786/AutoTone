# 01 — Stack Decisions (with pros, cons, risks and revisit triggers)

Format per decision: options → comparison → **Decision** → why → risks/mitigation → revisit if.
If you change any decision, write an ADR (`docs/adr/`) and update this file in the same PR.

---

## D1. Core engine language

| Option | Pros | Cons |
|---|---|---|
| **Rust** ✅ | Memory safety on untrusted image data; one toolchain for Windows/Android/iOS/Linux CI; `wgpu` is Rust-native; Tauri is Rust (zero-FFI desktop); UniFFI generates Kotlin/Swift bindings; cargo = reproducible builds, `cargo-deny`, `cargo-fuzz`, `criterion` | Slower to write than C++ for some numeric code; smaller computer-vision ecosystem (we implement our own ops); FFI to LibRaw/ONNX Runtime needs `unsafe` wrappers; longer compile times |
| C++20 | Best CV ecosystem (OpenCV, Halide); LibRaw/ONNX Runtime/Halide are native C++; lots of reference code | Memory-safety risk in decoder-adjacent code; CMake/NDK/Gradle/Xcode build matrix is heavy; need separate UI bridge per platform (JNI, Obj-C++); sanitizers help but don't replace safety |
| Kotlin Multiplatform / Swift per platform | Idiomatic per platform | Duplicated engine = divergent pixels. Rejected. |

**Decision:** Rust. **Why:** correctness and parity across platforms matter more than raw authoring speed, and the Claude Code agent works well with Rust's compiler feedback loop.
**Risks:** LibRaw is C++ → wrap C API only, fuzz it, optionally decode in a sandboxed child process on desktop. Slower CV bring-up → mitigated by writing the pipeline spec in docs/03 with formulas.
**Revisit if:** the CPU reference path becomes the bottleneck and Halide AOT would clearly outperform hand-written WGSL+rayon on a target we care about.

---

## D2. RAW decoding

| Option | Pros | Cons |
|---|---|---|
| **LibRaw** ✅ | Broadest camera support, actively maintained, C API, can output linear 16-bit in a chosen color space, half-size fast preview, metadata (WB, matrices, black/white levels) | LGPL-2.1 / CDDL-1.0 dual license (obligations apply); C++ code base (memory-safety risk); optional "demosaic packs" are GPL — **must not be enabled** |
| rawler/rawloader (Rust) | Pure Rust, easy build, safer | LGPL; narrower camera coverage; slower to get new cameras; fewer color-matrix details |
| RawSpeed | Fast, used by darktable | LGPL, C++, smaller API surface for our use |
| Adobe DNG SDK | Reference for DNG | Only DNG; separate license review |

**Decision:** LibRaw, built from a pinned git submodule, with **demosaic packs disabled**, `USE_ZLIB` + `USE_JPEG` enabled (needed for deflate/lossy DNG from phones), OpenMP disabled on mobile.
**License path:** choose **CDDL-1.0** (file-level copyleft, allows static linking) for iOS and for any static build; LGPL dynamic linking acceptable on Windows/Android if preferred. Ship LibRaw license texts and publish any modifications to LibRaw files. See docs/10.
**Risks:** parser CVEs → fuzzing, pinned updates, sandbox process on desktop. Coverage gaps → keep `rawler` as an evaluated fallback behind the `RawBackend` trait.
**Revisit if:** a pure-Rust decoder reaches parity on our test corpus and license review is simpler.

### D2a. Who does the demosaic?

| Option | Pros | Cons |
|---|---|---|
| **LibRaw DHT/AHD demosaic in v1 (`LibRawBackend`)** ✅ | Ships quickly with good quality, X-Trans supported | Not on GPU; less control; slower full-res |
| Own demosaic (Malvar-He-Cutler for preview; edge-directed RCD-style from the paper for export) in `NativeBackend` (Phase 7) | Full GPU path, unified color pipeline, tunable | Work; X-Trans needs separate algorithm; must match LibRaw within ΔE tolerance |

**Decision:** two backends behind one trait. v1 ships `LibRawBackend` (decode + DHT demosaic + camera WB + camera matrix → linear Rec.2020, 16-bit) and uses LibRaw `half_size` for instant preview. `NativeBackend` (Bayer first) is built later and enabled only when parity benchmarks pass (docs/09). **Never copy GPL demosaic code (AMaZE, RawTherapee RCD source)**; implement from published papers only.

---

## D3. Image processing engine

| Option | Pros | Cons |
|---|---|---|
| **Own ops on wgpu (WGSL) + CPU reference** ✅ | One shader source for DX12/Vulkan/Metal; GPU real-time sliders; no heavy deps; total control of parity with PyTorch | We write every op; need tiling and memory management; two implementations (GPU + CPU reference) to keep in sync |
| OpenCV | Huge function library; fast to prototype | Large binary on mobile; CPU-centric (OpenCL on mobile unreliable); we'd still need custom GPU path; build pain on Android/iOS. **Allowed only in Python research tooling, never shipped.** |
| Halide | Excellent scheduling, AOT to many targets | Learning curve; separate build step; GPU backends vary; harder for the agent to debug |
| libvips | Fast CPU streaming | CPU only; not designed for interactive sliders |

**Decision:** wgpu for the shipped path, CPU reference in `at-pipeline-ref` as (a) test oracle, (b) fallback when no usable GPU adapter. Parity enforced in CI using software Vulkan (lavapipe) and on real GPUs in the device lab.
**Risks:** GPU driver bugs (esp. Android) → feature detection, known-bad-driver denylist, automatic CPU fallback, telemetry of fallback rate (opt-in).
**Revisit if:** mobile GPU compute coverage is worse than ~90% of target devices.

---

## D4. GPU API abstraction

| Option | Pros | Cons |
|---|---|---|
| **wgpu** ✅ | Metal/DX12/Vulkan from one API; WGSL; software fallback adapters; maintained | API churn between versions (pin and upgrade deliberately); some Android driver quirks; compute-only subset used |
| Native DX12 + Metal + Vulkan | Max control | 3× the code |
| OpenCL | Compute-friendly | Absent/unreliable on iOS, patchy on Android, Windows via vendor drivers |
| CUDA | Fastest on NVIDIA | NVIDIA only |

**Decision:** wgpu with compute shaders only. Intermediate buffers are storage buffers of `vec4<f32>`; tile ≤ 2048×2048 including halo.

---

## D5. Inference runtime

| Option | Pros | Cons |
|---|---|---|
| **ONNX Runtime** ✅ | One model format for all platforms; execution providers (DirectML on Windows, CoreML on iOS, XNNPACK/CPU on Android); mature quantization tooling; Rust `ort` crate | Binary size (use minimal/reduced-operator builds); `ort` crate and mobile packaging need care; NNAPI is deprecated on recent Android → treat as optional |
| LiteRT (TFLite) | Small, great on Android (GPU/NPU delegates) | Different model format; PyTorch→TFLite conversion friction; second pipeline for Windows |
| Core ML native | Best on Apple | Apple only |
| ncnn / MNN | Small, fast, Vulkan | Smaller ecosystem; conversion friction |
| tract (pure Rust ONNX) | Trivial builds, no native deps | CPU only, fewer ops; fine for tiny nets |
| Burn / Candle | Rust-native training/inference | Younger; fewer deployment targets |

**Decision:** ONNX Runtime behind `trait Predictor`. Default to CPU/XNNPACK for the tiny ParamNet (it is small enough that accelerators rarely help); DirectML optional on Windows; benchmark-gate any NPU/NNAPI use.
**Fallback:** `tract` implementation of `Predictor` for platforms where ORT packaging is blocked. Keep both compiling in CI.
**Revisit if:** ORT binary size or build complexity blocks mobile releases.

---

## D6. Color management

| Option | Pros | Cons |
|---|---|---|
| **Own OKLab/OKLCH + primaries-derived matrices; own ICC matrix/TRC reader (ADR 0004)** ✅ | OKLab is simple and perceptually good for sat/vibrance and gamut mapping; display profiles are matrix/TRC, so a small reader covers them without a CMM | Own code must be tested against references; LUT/CMYK profiles are rejected |
| OpenColorIO | Industry standard | Heavy, C++ dependency, overkill for us |
| skcms | Small, BSD | Less feature-complete for writing profiles |

**Decision:** working space linear Rec.2020 (f32). Output sRGB default, Display P3 optional, embed ICC with the matrix/TRC reader in `at-io` (ADR 0004). All RGB↔XYZ matrices are **computed from primaries and white point at build/test time**, not typed from memory (see docs/03 §1).

---

## D7. Desktop shell (Windows)

| Option | Pros | Cons |
|---|---|---|
| **Tauri 2 + React/TS** ✅ | Rust backend = engine in-process, small installers (~tens of MB), WebView2 on Windows, large web UI ecosystem and talent pool, updater + bundler (NSIS/MSI) built in, can later target macOS/Linux | WebView2 dependency (Evergreen runtime, installer bootstraps it); big images must not cross IPC as JSON — use custom protocol / binary channels; some native integrations need Rust plugins |
| Electron | Consistent Chromium; huge ecosystem | 100+ MB installers; engine via native addon (N-API) adds an FFI layer; higher memory |
| WinUI 3 / .NET | Native Windows look, great tooling | Windows only; engine via P/Invoke/C ABI; no UI reuse |
| Qt 6 | Mature, native performance, can embed GPU surfaces | LGPL/commercial licensing complexity; C++ UI code; heavier |
| egui / iced (pure Rust) | One language, GPU-native | Immature accessibility, text input/IME, theming; harder to hire for |
| Flutter desktop | One UI across mobile + desktop | Image-editor-grade controls and file handling less mature; engine bridge needed |

**Decision:** Tauri 2. Previews are rendered by the engine and delivered through a **custom URI scheme / binary IPC** as RGBA or JPEG, drawn to `<canvas>`/`ImageBitmap`. TS never does pixel math.
**Frontend:** React + TypeScript + Vite + Zustand + Radix UI primitives + CSS variables (own design tokens). React chosen for ecosystem, hiring pool and component availability.
**Revisit if:** WebView2 rendering latency for 60 fps preview is insufficient → move preview surface to a native wgpu child window while keeping React for chrome.

---

## D8. Mobile UI

| Option | Pros | Cons |
|---|---|---|
| **Native: Kotlin+Compose (Android first), SwiftUI (iOS later)** ✅ | Best camera/RAW capture control (Camera2/CameraX, AVFoundation), best performance/battery, first-class platform APIs, engine via UniFFI | Two UI codebases; need Kotlin and Swift skills |
| Flutter | One UI codebase, good animation | Camera RAW and low-level control still need platform channels; texture sharing with the engine is more work |
| React Native | JS skills reuse | Heavy bridging for camera + large buffers; performance risk for image tools |
| Kotlin Multiplatform + Compose Multiplatform | Share UI logic | iOS camera still native; less proven for image-heavy apps |

**Decision:** native UIs. **Android first** (broadest reach, one fewer store hurdle, pairs with Windows), iOS after. UIs are thin: they render engine frames, show sliders and call `Session`. Shared UX behaviors are specified once in docs/06.
**Mitigation for two UIs:** keep all logic (state machine for Auto/Overridden/Locked, slider mapping, suggestions explanation strings) in the engine (`at-engine::ui_state`) and expose via UniFFI so platform code is presentation only.

---

## D9. Rust ↔ native bridge

| Option | Pros | Cons |
|---|---|---|
| **UniFFI** ✅ | Generates Kotlin/Swift (and Python for tests) from one interface; supports objects, callbacks, async-ish patterns | Large buffers need care (byte arrays copy; use direct buffers/shared handles for hot paths); generated code adds some boilerplate |
| Manual JNI + C ABI | Maximum control | Lots of hand-written, error-prone glue |
| flutter_rust_bridge | Great if Flutter | Not needed with native UIs |
| cbindgen (C ABI) | Universal | Manual wrappers per language |

**Decision:** UniFFI for control-plane calls. For frames: Android uses a direct `ByteBuffer`/`AHardwareBuffer` hand-off (ADR once measured); iOS uses `IOSurface`/`CVPixelBuffer`. Start with a simple copy path, measure, then optimize.

---

## D10. ML training stack

| Option | Pros | Cons |
|---|---|---|
| **PyTorch** ✅ | Dominant ecosystem, easy differentiable ops, `torch.onnx` export, pretrained backbones (check licenses) | Need discipline to keep the differentiable op implementations numerically identical to Rust |
| JAX | Fast, functional | Smaller export story to ONNX/mobile |
| TensorFlow | TFLite path | Heavier; research code mostly PyTorch now |

**Decision:** PyTorch + ONNX + onnxruntime parity tests. Experiment tracking: MLflow local (self-hostable, no data leaves) or Weights & Biases if the human approves. Data/version control: DVC or git-lfs for small sets; large corpora stored outside git with checksummed manifests.

---

## D11. Model design

| Option | Pros | Cons |
|---|---|---|
| **ParamNet: small CNN predicts slider parameters, differentiable renderer in the loss** ✅ | Interpretable, slider-compatible (core to semi-auto), tiny, fast, easy personalization, uncertainty possible | Limited to what global parameters can express |
| Image-adaptive 3D LUT (predict LUT weights) | Rich color/tone control, real-time | Not slider-interpretable; harder to explain/override; keep as a v2 "Look head" |
| Full image-to-image enhancer (UNet/GAN) | Most expressive | Heavy, artifact risk, not editable, hard to guarantee determinism and IP cleanliness |
| Zero-DCE-style low-light curve estimation | Tiny, great for dark images | Special-case; add as optional module |

**Decision:** v1 ParamNet (global parameters) + classical sharpen/denoise rules; v2 adds a 3D-LUT look head and optional low-light module.

---

## D12. Sidecar / persistence

| Option | Pros | Cons |
|---|---|---|
| **JSON sidecar next to original (`IMG_0001.NEF.atedit.json`) + app-level SQLite for catalog/recents (Phase 5)** ✅ | Human-readable, versioned, portable, diffable | Not understood by other tools |
| XMP sidecar | Interop with other software | Adobe-specific namespaces/semantics; semantics won't match our pipeline |
| Embedded in file | Single file | Modifies originals — forbidden |

**Decision:** JSON sidecar with `schema` and `pipeline_version`; optional XMP export later for metadata only (rating/keywords), not for adjustments.

---

## D13. Build, CI, packaging

- **Cargo workspace**, `just`, `cargo-nextest`, `cargo-deny`, `cargo-about` (notices), `cargo-fuzz`, `criterion`, `sccache`.
- **GitHub Actions** (Windows, Linux, macOS runners). Android via Gradle + `cargo-ndk`. Windows installers via Tauri bundler (NSIS per-user + MSI).
- Pros: standard, cheap, good caching. Cons: macOS minutes are costly → run iOS jobs on tags/nightly only.

## D14. Crash reporting & analytics

- **Sentry** (self-hosted or SaaS) for crashes, **opt-in**, with scrubbing of paths/filenames. Analytics: PostHog (self-hostable) opt-in, event allowlist in docs/06 §9.
- Pros: mature, minidump support for Rust. Cons: privacy policy and consent UI needed.

## D15. Image I/O crates

| Task | Choice | Notes |
|---|---|---|
| JPEG decode | `zune-jpeg` | Fast, pure Rust |
| JPEG encode | `mozjpeg` (desktop), `jpeg-encoder` (mobile) | mozjpeg for size/quality; pure Rust encoder eases mobile builds |
| PNG/TIFF | `png`, `tiff` | 16-bit support |
| EXIF read | `kamadak-exif` | |
| Metadata/ICC copy | `img-parts` | Segment-level copy without GPL libs |
| ICC | own matrix/TRC reader (`at-io`, ADR 0004) | project code; `lcms2` (MIT) only if a LUT-only profile must be supported |
| **Avoid** | exiv2 (GPL), ExifTool in shipped builds (dev/test only), libheif+x265 (GPL/patents) | |

## D16. Test & dev tooling

`proptest` (properties), `insta`-style snapshot for JSON, custom golden-image harness (docs/09), `criterion` benches, Python `pytest` + `hypothesis` for ml ops, Playwright for desktop E2E, Android instrumented tests + Firebase Test Lab/AWS Device Farm (optional) for device matrix.

---

## Dependency approval table (agent may use without asking)

`wgpu`, `ort`, `tract`, `rayon`, `wide`, `lcms2` (only if LUT profiles are needed, ADR 0004), `zune-jpeg`, `mozjpeg`, `jpeg-encoder`, `png`, `tiff`, `kamadak-exif`, `img-parts`, `fast_image_resize`, `serde`, `serde_json`, `thiserror`, `tracing`, `uniffi`, `tauri` (+official plugins), `criterion`, `proptest`, `cargo-fuzz`, `bytemuck`, `half`, `bindgen`, `cc`, `rusqlite`, `sha2`, `ed25519-dalek`.
Anything else → check license (docs/10) and ask.
