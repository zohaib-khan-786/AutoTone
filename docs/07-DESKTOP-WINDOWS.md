# 07 — Desktop (Windows) Specification

## 1. Targets

- Windows 10 22H2+ and Windows 11, **x64 first**, **ARM64** second (Snapdragon X-class laptops; build `aarch64-pc-windows-msvc`, ORT CPU/DirectML).
- Rust MSVC toolchain, Tauri 2, WebView2 Evergreen runtime (bootstrapped by installer).
- Optional later: macOS/Linux builds reuse the same code (not a v1 commitment).

## 2. App structure

```
apps/desktop/
  src/                      React + TS (Vite)
    components/             Slider, ParamGroup, Histogram, Viewer, Filmstrip, Toasts
    state/                  Zustand stores (mirror of EditState from engine; no business logic)
    ipc/                    typed wrappers over Tauri commands/events
    i18n/                   ICU messages
  src-tauri/
    src/main.rs             app setup, window, menu, file associations
    src/commands.rs         thin commands calling at-engine
    src/preview_protocol.rs custom URI scheme "preview://"
    tauri.conf.json, capabilities/, icons/, installer/ (NSIS/MSI config)
```

## 3. IPC design (performance-critical)

- **Control plane:** Tauri commands with small JSON/serde payloads: `open_image`, `apply_action`, `suggest`, `export`, `get_state`, `get_capabilities`, `cancel`.
- **Events:** `state_changed`, `preview_ready{request_id, w, h}`, `export_progress`, `error`.
- **Pixel plane:** never JSON/base64. The frontend requests `preview://frame/{session}/{request_id}` (custom URI scheme handler returns `image/x-rgba` or `image/jpeg` bytes), decodes into `ImageBitmap`, draws to canvas. For 4K previews use RGBA8 uncompressed or WebP lossy q92 (benchmark; ADR for the choice).
- **Latest-wins:** frontend sends `request_id`; stale responses ignored; engine drops superseded jobs.
- Binary channels (`tauri::ipc::Channel`) for streaming export progress.
- If sustained preview latency > budget (CLAUDE.md §8), escalate to **native wgpu child window** for the viewer (ADR).

## 4. Windows-specific behaviors

| Area | Requirement |
|---|---|
| File associations | `.nef .nrw .cr2 .cr3 .arw .raf .orf .rw2 .pef .srw .dng .jpg .jpeg .png .tif .tiff .heic .webp` ("Open with"; not default unless user chooses) |
| Drag & drop | Files and folders onto window and app icon |
| Single instance | Second launch forwards file paths to running instance |
| High-DPI | Per-monitor DPI aware; canvas scaled by `devicePixelRatio` |
| Color | Query display ICC profile (Windows color APIs via `windows` crate) to color-manage preview; fallback sRGB |
| GPU | DX12 via wgpu; fallback Vulkan; fallback WARP/CPU reference; hybrid-GPU laptops: prefer high-performance adapter, user setting to override |
| Long paths, Unicode | `\\?\` handling, UTF-16 paths, tested with emoji and RTL names |
| Storage | App data in `%LOCALAPPDATA%\Autotone` (cache, models, logs); sidecars next to originals; if folder is read-only, fall back to `%LOCALAPPDATA%\Autotone\sidecars` keyed by hash |
| Power | On battery: cap preview fps to 30, defer batch jobs |
| Accessibility | Narrator tested, keyboard shortcuts documented, high-contrast theme |
| Updates | Tauri updater with signed update manifest (ed25519), HTTPS, staged rollout flag |

## 5. Decoder sandbox (security)

- RAW decode runs in a **child process** (`autotone-decoder.exe`) with a Windows **Job Object** (memory cap, no child processes) and low-integrity token where feasible. It receives a file handle/path and returns decoded pixels via shared memory or a pipe.
- Rationale: RAW parsers are a classic attack surface. Overhead target < 30 ms.
- Config flag `decoder_sandbox` (default on in release). Crash in child → error toast, app stays alive.

## 6. Installer & distribution

- **NSIS per-user installer** (no admin) as the primary; **MSI** for enterprise; optional **MSIX/Microsoft Store** (Store handles signing, avoids SmartScreen reputation issues).
- Installer includes: app, models, WebView2 bootstrapper, VC++ redistributable only if needed (prefer static CRT: `-C target-feature=+crt-static`).
- Size target ≤ 60 MB (compress; ORT minimal build; strip symbols; LTO + `opt-level=3`, `codegen-units=1`).
- **Code signing** (docs/11 §4). Every shipped `.exe`, `.dll`, installer and updater payload is signed and timestamped.
- Uninstaller leaves user photos/sidecars untouched; optional "remove app data" checkbox.

## 7. Settings (desktop)

Language · Theme · Default export folder/preset · "Auto on open" · Auto strength default · GPU adapter · Cache size limit · Telemetry consent · Personalization on/off/reset · Decoder sandbox (advanced) · Reset settings.

## 8. Windows testing matrix

| Dimension | Values |
|---|---|
| OS | Win10 22H2, Win11 23H2/24H2 |
| GPU | NVIDIA (recent + 3 yrs old), AMD, Intel iGPU, Qualcomm Adreno (ARM64), no-GPU VM (WARP) |
| Displays | 100%/150%/200% DPI, multi-monitor mixed DPI, wide-gamut display with ICC |
| Files | 12 MP – 100 MP RAW, network drive, OneDrive placeholder files (hydrate on read), read-only folders |
| Install | Clean install, upgrade from previous, per-user vs machine-wide, uninstall |
| Security | Defender SmartScreen behavior with signed build, AV false-positive check before release |

## 9. Desktop E2E tests

Playwright (WebView2 via `tauri-driver`/WebDriver): open sample RAW → Auto → assert histogram changed and state chips → drag slider → export → compare against golden within tolerance → reopen sidecar → identical render. Run nightly on a Windows runner (software GPU) plus weekly on a real-GPU machine.

## 10. Acceptance (Phase 2/3 desktop)

- [ ] Cold start ≤ 1.5 s to window ready; open 24 MP NEF ≤ 1.5 s to first preview.
- [ ] Preview update ≤ 33 ms on reference GPU; ≤ 100 ms on WARP at 1080p.
- [ ] Signed installer passes SmartScreen reputation path (Store or EV/OV/Trusted Signing).
- [ ] 8-hour soak: no memory growth > 5% over baseline while opening/closing 500 images.
- [ ] Decoder sandbox crash test (fuzzed corrupt files) never takes down the app.
