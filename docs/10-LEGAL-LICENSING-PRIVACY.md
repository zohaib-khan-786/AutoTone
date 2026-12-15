# 10 — Legal, Licensing & Privacy

> This is engineering guidance, not legal advice. Before commercial launch, have a lawyer review: license compliance, dataset rights, privacy policy, trademark clearance.

## 1. Hard rules

1. **No vendor firmware or processor code.** Do not download, dump, disassemble, emulate or reuse Nikon EXPEED, Canon DIGIC or any camera firmware/ISP binaries or reverse-engineered projects (Nikon Hacker, firmware dumps). Magic Lantern and CHDK are GPL and are *references for how cameras expose data only* — do not copy their code.
2. **No vendor assets or names.** Do not ship Nikon Picture Control (`.NP*`) files, Canon Picture Style (`.pf2/.pf3`) files, vendor ICC/DCP profiles, or vendor trademarks in UI, presets, store listings or marketing. Reading metadata from a *user's own* files is fine.
3. **Algorithms from papers are OK; code is licensed.** Implement from published algorithm descriptions; do not copy source from GPL projects (RawTherapee, darktable, ART, dcraw-GPL parts) into shipped code. Reading them to understand behavior is allowed; writing your implementation without pasting is the line. Prefer clean implementation from the original paper.
4. **No GPL/AGPL (or LGPL statically linked without compliance) in shipped binaries.** `cargo deny` bans them (config below).

## 2. Dependency license matrix (verify versions at pinning time)

| Component | License (verify) | Use | Obligation / note |
|---|---|---|---|
| LibRaw | LGPL-2.1 **or** CDDL-1.0 (dual) | RAW decode | Choose CDDL for static/iOS; ship license text; publish modifications to LibRaw files; **do not enable GPL demosaic packs** |
| libjpeg-turbo (via LibRaw/mozjpeg) | BSD/IJG/zlib-style | JPEG | Attribution |
| zlib | zlib | DNG deflate | — |
| wgpu | MIT/Apache-2.0 | GPU | Attribution |
| ONNX Runtime | MIT | Inference | Attribution; check bundled third-party notices of the build you ship |
| tract | MIT/Apache-2.0 | Fallback inference | — |
| own ICC reader (`at-io`, ADR 0004) | project code | matrix/TRC ICC | — |
| lcms2 (not used) | MIT | ICC, only if LUT profiles are added | — |
| Tauri / WebView2 | MIT/Apache-2.0 / Microsoft redistributable terms | Desktop shell | WebView2 runtime redistribution per Microsoft terms |
| UniFFI | MPL-2.0 | Bindings generator | MPL file-level copyleft: keep generated/derived UniFFI files' notices; don't modify UniFFI library sources without publishing those files (generated output is ours) — confirm with counsel |
| rayon, serde, bytemuck, half, etc. | MIT/Apache-2.0 | Utility | Attribution |
| mozjpeg | BSD-style (IJG/zlib) | JPEG encode | Attribution |
| PyTorch, ONNX | BSD-3 / Apache-2.0 | Training only | Not shipped |
| OpenCV | Apache-2.0 | **Python research only** | Not shipped |
| Infinite-ISP, OpenISP, HDR+ reference code | Check each (Apache/MIT/other) | Architecture references | If any code is reused, comply with its license; default = reference only |
| RawTherapee, darktable, ART | GPL | **Reference only, never copy code** | — |
| exiv2 | GPL | **Banned** | Use `kamadak-exif`, `img-parts` |
| ExifTool | Artistic/GPL | Dev/test tooling only | Never shipped |
| libheif / x265 / ffmpeg-GPL | LGPL/GPL + HEVC patents | **Avoid** | Use platform decoders (Windows HEVC extension, Android `ImageDecoder`, iOS ImageIO) |

`deny.toml` (create in Phase 0): allow = MIT, Apache-2.0, BSD-2/3, ISC, Zlib, Unicode-DFS-2016, MPL-2.0 (reviewed), CDDL-1.0 (LibRaw only, via exception); deny = GPL-*, AGPL-*, LGPL-* (except via explicit reviewed exceptions), unknown/missing license; ban crates with known advisories; skip-tree duplicates reviewed.
Generate `THIRD_PARTY_NOTICES.md` and in-app Licenses screen with `cargo-about` (+ Gradle license plugin, npm license checker); CI fails if outdated.

## 3. LibRaw compliance checklist

- [ ] Pinned git submodule, version recorded.
- [ ] Built with demosaic-pack GPL flags **off** (verify with `libraw_version()`/build config check test).
- [ ] License option documented per platform (CDDL for iOS/static).
- [ ] License text in installer and app.
- [ ] Any patches published and listed (CDDL: modified files source availability).
- [ ] Source offer text in Licenses screen if LGPL dynamic path is used.

## 4. Trademarks and naming

- Do not use "Nikon", "Canon", "EXPEED", "DIGIC", "Picture Control", "Picture Style", "RAW by X" in product or preset names. Factual compatibility statements ("opens NEF/CR3 files") are fine in documentation and store descriptions as nominative use — keep it plain and non-endorsing, add a trademark disclaimer.
- Run a trademark and domain search for the final product name in target markets before launch.

## 5. Training-data rights

- **Public datasets:** treat as **research-only** until the license is verified in writing. Specifically: MIT-Adobe FiveK (images under Adobe/photographer terms — verify), PPR10K, SID, RAISE, HDR+ dataset — **do not train the shipping model on them without confirmed commercial-use permission.** Use them for prototyping, baselines and ablations only; document in `ml/DATASETS.md` with license text copies and decision.
- **Pretrained weights:** check license and training-data provenance (ImageNet-derived weights carry unresolved ambiguity for some users). Default plan: train ParamNet-A from scratch.
- **Own dataset:** signed contributor agreements (training and derivative-model rights, model-use disclosure), retoucher contracts (work-for-hire/assignment + permission to train), model releases for recognizable people where required, no scraping.
- **Models are artifacts of their data:** keep a `MODEL_CARD.md` per release (data sources, licenses, intended use, limitations, fairness results).
- Keep an audit trail (`ml/data/manifest.parquet` + license column); a CI check fails training runs that reference unlicensed rows when `--commercial` is set.

## 6. Privacy principles

1. Local processing; no image leaves the device by default.
2. Telemetry opt-in with an allowlist (docs/06 §9); no pixels, filenames, paths, GPS, or device-unique identifiers; random rotating install ID.
3. Crash reports opt-in and scrubbed (strip user paths, filenames).
4. Personalization data stays on-device; user can export/delete.
5. Metadata: preserve original EXIF by default; provide "Strip location" export option (default **on** for share-sheet exports on mobile).
6. Minors: no collection from users under the applicable age; no behavioral ads; no third-party ad SDKs.
7. Data retention and deletion process documented for any opt-in contribution program.
8. Comply with applicable regimes in target markets (e.g., GDPR/UK GDPR, CCPA/CPRA, and local data-protection laws) — consult counsel for the launch markets.

## 7. Store disclosures

- Google Play Data safety form and Apple privacy labels must match the actual telemetry/crash settings (default: "no data collected" when consent is off).
- Privacy Policy and Terms hosted at a stable URL; linked in-app and in stores.
- Open-source license screen reachable from Settings.

## 8. Security

- Untrusted-file hardening: fuzzing, sandboxed decoder (desktop), memory limits, timeouts, no panics across FFI.
- Supply chain: lockfiles committed, `cargo-deny` + `cargo audit` in CI, pinned GitHub Actions by SHA, SBOM (CycloneDX) generated per release, reproducible-build notes.
- Updates and models: signed manifests (Ed25519), HTTPS, rollback protection (monotonic version).
- Secrets: never in repo; signing keys in HSM/cloud KMS or CI secrets with environment protection.

## 9. Export-control and patents (flag to counsel)

- Encryption: only standard OS TLS used → typically no special export filing, but confirm.
- Patents: image-processing techniques (e.g., certain demosaic/tone-mapping methods) can be patented; prefer well-known, expired or widely implemented methods and have counsel review before launch.
