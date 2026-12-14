# 06 — UX Specification (Auto / Semi-auto / Manual)

Behavior here is **shared by all platforms**. State logic lives in `at-engine::ui_state`; platform UIs only present it.

## 1. Principles

1. **One tap to good.** Opening an image shows the neutral render instantly; Auto is one tap (or auto-applied if the user enables "Auto on open").
2. **Never take control away.** Every automatic value is visible and overridable.
3. **Explain, don't mystify.** Short reason strings ("Brightened ~0.8 EV", "Noise reduced for ISO 6400").
4. **Non-destructive and reversible.** Undo/redo always; "Reset" per parameter and global.
5. **Fast feedback.** Slider drags update at ≥ 30 fps on the proxy; full quality settles within 250 ms after release.

## 2. Panels and controls

**Groups (collapsible):** Light (Exposure, Contrast, Highlights, Shadows, Whites, Blacks) · Color (Temperature, Tint, Vibrance, Saturation) · Detail (Clarity, Sharpen amount/radius/detail, Noise luma/chroma) · Look (look picker + strength) · Crop (Phase 5).

**Global bar:** `Auto` button · **Auto strength** slider (0–150%) · `Before/After` · `Undo/Redo` · `Reset all` · `Export`.

### Per-slider anatomy
- Label, numeric field (double-click to type), slider with **detents at 0 and at the suggested value** (ghost tick drawn at suggestion).
- State chip: `Auto` (blue dot), `Edited` (hollow dot), `Locked` (lock icon).
- Reset: double-click label or reset icon → returns to **suggested** value (if a suggestion exists) else neutral.
- Group-level "Auto" toggle: re-applies suggestion to all unlocked sliders in the group.
- **Sharpen amount is additive (decision 2026-12-14):** the engine always runs a
  fixed internal capture-sharpening stage derived from the blur score
  (docs/03 §E3, docs/04 §5). The slider only adds on top of it, so `0` means
  "no *additional* sharpening" — never "no sharpening". The tooltip and the
  numeric field say *additional*, and `Reset` returns to `0` (neutral), not to
  the auto baseline. The suggested value is drawn as the ghost detent like any
  other slider.

## 3. Mode behaviors

| Action | Result |
|---|---|
| Tap **Auto** | Compute `Suggestion` (≤ 1.5 s; spinner after 300 ms); apply to all unlocked params (state `Auto`); toast with up to 3 reason chips; Undo restores prior state |
| Drag any slider | That param → `Edited`; others unchanged (**no hidden re-solves**) |
| Auto strength slider | Scales only `Auto`-state params: `value = neutral + s·(suggested − neutral)` |
| **Re-suggest** (menu) | Recomputes the suggestion on the current neutral render; updates ghost ticks; leaves `Edited`/`Locked` values untouched |
| Manual mode | Starts at neutral; `Auto` available as an action |
| Lock | Freezes value across Auto/Re-suggest/Reset-all-auto |
| Reset all | Everything to neutral (confirm if edits > 3) |

Mode label is derived, not user-set: **Auto** (all params in `Auto`), **Semi-auto** (mix), **Manual** (none `Auto`). Show it as a subtle badge.

## 4. Before / After

- Hold `\` (desktop) or press-and-hold the Compare button (mobile) → show original neutral render.
- Split view (vertical draggable divider) toggle; sync zoom/pan.
- Compare against *"Auto"* as a third state (neutral · auto · current) via a segmented control.

## 5. Histogram and warnings

- RGB + luminance histogram of the **display render**; toggles for clipping overlays (highlights red, shadows blue) on `J` key / button.
- Gentle warnings: "Highlights clipping in 3% of pixels", "Shadows crushed" — informational only.

## 6. Viewer

- Fit/fill/100% (100% uses full-res tile rendering on demand), smooth wheel zoom, pan with drag/space, keyboard `+/-/0`.
- Rendering policy: while dragging, render proxy (≤ 2048); when idle ≥ 150 ms, refine visible region at needed resolution (tiles).
- Color managed to the display where the platform allows; otherwise sRGB assumption (documented).

## 7. Batch (Phase 5)

- Filmstrip grid; select many → `Auto` applies per-image suggestion.
- **Sync adjustments:** copy from reference image; optionally "relative exposure" (match brightness of reference rather than copying EV).
- Progress + cancel; results as sidecars; export queue with presets (JPEG sRGB 2048px web, full-res 95%, 16-bit TIFF).

## 8. Mobile specifics

- Bottom sheet with group tabs; large-hit sliders (≥ 48 dp), haptic detent at 0 and suggested value, two-finger pinch zoom, long-press Compare.
- Gesture: vertical swipe on image to adjust exposure (optional, off by default).
- Share sheet export; save to gallery with album "Autotone".
- Camera mode (Phase 6): see docs/08.

## 9. Telemetry (opt-in, allowlist)

First-run consent screen (default **off**). Events (no pixels, no filenames, no GPS, random install ID):
`app_open`, `suggest_requested{source,latency_ms,fallback}`, `suggestion_applied{auto_strength}`, `param_edited{param, delta_bucket}`, `export{format,size_bucket}`, `error{code}`, `gpu_fallback{reason}`.
Settings page shows exactly what is collected with a "View recent events" list.

## 10. Accessibility and i18n

- Full keyboard navigation (desktop), screen-reader labels (WebView ARIA / TalkBack / VoiceOver), minimum contrast 4.5:1, scalable text, reduced-motion respect.
- Strings externalized (ICU message format); initial locales: English; RTL-ready layout. Slider values always numeric-visible (no color-only meaning).

## 11. Empty/edge states

Unsupported file → explain format and offer "Open anyway as image" if a fallback decoder works. Corrupt file → non-blocking message. GPU unavailable → run on CPU with a "Slower mode" notice. Model unavailable → "Using classical Auto" subtle note in Auto toast. Very large image (> 100 MP) → warn about time and memory, process tiled.

## 12. Acceptance checklist (UX)

- [ ] Auto→Undo→Redo returns exact states.
- [ ] Locked param never changes by any automatic action (property test).
- [ ] Auto strength 0% equals neutral; 100% equals suggestion; 150% extrapolates within clamps.
- [ ] Slider drag never blocks the UI thread (no frame > 50 ms in profiler).
- [ ] Sidecar save/load reproduces identical render.
