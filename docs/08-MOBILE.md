# 08 — Mobile Specification (Android first, iOS later) incl. Camera

## 1. Android

### 1.1 Targets
- `minSdk 26` (Android 8.0), `compileSdk/targetSdk` = latest required by Google Play at release time (**verify current Play policy when releasing**), ABI: `arm64-v8a` (+ `x86_64` in debug/emulator only).
- GPU path requires Vulkan 1.1 compute; devices without it use the CPU reference path ("Slower mode").
- **16 KB page size:** all native libraries must be 16 KB-aligned (build with a recent NDK that defaults to it, or pass `-Wl,-z,max-page-size=16384`); CI verifies with `readelf`/`zipalign -P 16 -c`.

### 1.2 Structure
```
apps/android/
  app/                    single-activity Compose app
    ui/                   screens: Home(gallery), Editor, Export, Settings, Camera (Phase 6)
    engine/               Kotlin wrapper over UniFFI bindings, coroutine adapters
    di/                   Hilt modules
  engine-bindings/        generated Kotlin + jniLibs (arm64-v8a)
  build-logic/            convention plugins; cargo-ndk task producing .so
```
- Architecture: MVVM/MVI, `StateFlow<EditUiState>` mirrored from engine `EditState`; no tone/color logic in Kotlin.
- All engine calls on `Dispatchers.Default` via a single-threaded engine dispatcher; frames delivered via `FrameListener` → `Bitmap`/`ImageBitmap`.
- Image access: **Storage Access Framework / MediaStore** (scoped storage); never require broad storage permissions. Sidecars: stored in app-private storage keyed by content hash (cannot write next to MediaStore originals); optional export of sidecar.
- Save results to MediaStore `Pictures/Autotone` with proper EXIF/ICC.
- Background batch via `WorkManager` (foreground service type for long jobs), respects battery saver.

### 1.3 Performance and memory
- Decode RAW via LibRaw half-size for preview; full-res only for export; tile pipeline; peak ≤ 600 MB.
- Handle `onTrimMemory`: drop caches; export continues with smaller tiles.
- Thermal: monitor `PowerManager.thermalStatus`; reduce preview fps and ML frequency when throttled.
- Inference: ORT CPU/XNNPACK, ≤ 2 threads; NNAPI/GPU delegates only if benchmark-gated on target devices (NNAPI is deprecated in recent Android versions).

### 1.4 Android RAW/DNG notes
- Phone DNGs (Camera2 `DngCreator`) decoded by LibRaw; verify black level, CFA, color matrices and gain maps across Pixel/Samsung/Xiaomi samples.
- HEIC/AVIF/JPEG via platform `ImageDecoder` (honors HDR gain maps — keep gain map metadata; ultra-HDR support is backlog).

### 1.5 Permissions
Camera (only in camera mode), Photo picker (no permission), notifications (batch progress, Android 13+ runtime). No location permission — ever.

### 1.6 Play release specifics
AAB, Play App Signing, data-safety form consistent with docs/10 §7, 64-bit only, pre-launch report checked, staged rollout 5%→20%→100%, in-app update API optional.

## 2. iOS (Phase 7)

- SwiftUI, iOS 16+, Metal via wgpu, UniFFI Swift bindings packaged as an **XCFramework** (`aarch64-apple-ios`, `aarch64-apple-ios-sim`).
- **LibRaw must be used under CDDL-1.0 for static linking** (App Store); keep license texts in Settings → Licenses.
- Photos access via `PHPicker` (limited library friendly). HEIC/ProRAW via ImageIO / `PHAsset` resources; DNG ProRAW decoded by LibRaw (verify).
- Core ML EP in ORT optional; benchmark first.
- Build/sign on macOS runner; TestFlight beta; App Store privacy nutrition labels consistent with docs/10.

## 3. Camera module (Phase 6)

### 3.1 Goals
1. **Live auto-tone preview:** show the viewfinder with the engine's suggested correction applied (toggle), plus histogram and clipping zebra.
2. **RAW capture:** save DNG (+ processed JPEG) where hardware supports it.
3. **Post-capture suggestion:** after capture, open the editor with the suggestion pre-applied.
4. **Assist, don't fight the camera:** do not override the device's AE/AWB in v1; provide **hints** (e.g., "Underexposed ~1 EV — tap to compensate") that adjust exposure compensation only on user action.

### 3.2 Android implementation
- **CameraX** for preview/analysis/capture; **Camera2Interop** where RAW or manual control is required.
- RAW: check `REQUEST_AVAILABLE_CAPABILITIES_RAW` and `RAW_SENSOR` output; write DNG with `DngCreator` (include `CameraCharacteristics`, `CaptureResult`, orientation, thumbnail).
- Analysis stream: `ImageAnalysis` YUV_420_888 at ≤ 640×480, 10 Hz → classical stats (+ ParamNet-lite every 500 ms) in a background thread; **never block the preview**.
- Live correction rendering: a lightweight GPU pass (exposure, contrast, saturation, tone curve) in the preview shader; the full pipeline is only applied to the captured image. The same `Adjustments` math is used, so the captured result matches the preview within tolerance (test).
- Smoothing: EMA α = 0.2 and ±0.1 EV/s limiter to avoid pumping.
- Capture flow: capture RAW/JPEG → write to MediaStore → open editor with suggestion.
- Edge cases: camera in use, permission revoked mid-session, lens switch, low storage, thermal shutdown, process death.

### 3.3 iOS implementation
`AVCaptureSession` + `AVCapturePhotoOutput` with `availableRawPhotoPixelFormatTypes` (Bayer RAW) or ProRAW; `AVCaptureVideoDataOutput` at low-res for analysis; Metal preview shader; same smoothing.

### 3.4 Camera UX
Mode switch (Photo / RAW), histogram + zebra toggles, "Auto-tone preview" toggle with a clear on-screen indicator that the preview is corrected (WYSIWYG disclaimer), grid, level, tap-to-focus/exposure, flash, timer, volume-button shutter.

### 3.5 Camera acceptance
- [ ] Viewfinder ≥ 30 fps with analysis on, mid-range device.
- [ ] No ANR; analysis thread never starves camera pipeline.
- [ ] Captured DNG opens in our editor and in third-party viewers.
- [ ] Preview-vs-capture mean ΔE00 ≤ 3 on a test chart set.

## 4. Mobile device lab (minimum)

| Class | Examples (choose equivalents available) |
|---|---|
| Low | 3–4 GB RAM, Cortex-A55-class SoC, Android 8–10 |
| Mid | 6 GB, Snapdragon 6/7-series or Dimensity 700/800 class |
| High | Recent flagship (Snapdragon 8-series/Tensor/Exynos) |
| Tablet | 1 Android tablet for large-screen layout |
| iOS (later) | iPhone SE-class, mid, Pro |

Track per device: cold start, open 24 MP RAW, auto suggestion latency, preview fps, export time, thermal behavior, crash-free rate.

## 5. Mobile acceptance (Android MVP)

- [ ] Auto suggestion ≤ 3 s on mid device; export 24 MP ≤ 10 s.
- [ ] Peak memory ≤ 600 MB on 45 MP file.
- [ ] Works on devices without Vulkan 1.1 through CPU fallback (slower), no crash.
- [ ] Passes Play pre-launch report with no critical issues.
- [ ] Offline fully functional.
