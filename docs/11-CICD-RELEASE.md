# 11 — CI/CD & Release

## 1. Branching and versioning

- Trunk-based: `main` always releasable; short-lived feature branches; PRs required; squash merge; Conventional Commits.
- **App version** semver (`1.2.3`); **engine/pipeline version** (`PIPELINE_VERSION`) separate — bumped whenever pixel output changes; **model versions** per docs/05 §12.
- Release tags `vX.Y.Z`; changelog generated from commits (`CHANGELOG.md`).

## 2. GitHub Actions workflows

| Workflow | Trigger | Jobs |
|---|---|---|
| `ci.yml` | PR, push to main | `lint` (fmt, clippy, eslint, ktlint, ruff) · `test` (nextest, vitest, pytest) · `deny` (cargo-deny, cargo-audit) · `golden+parity` (Linux + lavapipe) · `bench` (regression gate on a pinned runner) · `docs` (link check) |
| `windows.yml` | PR (paths: apps/desktop, crates) + nightly | Build Tauri app, run Playwright E2E with software GPU, artifact: unsigned installer |
| `android.yml` | PR (paths: apps/android, crates) + nightly | `cargo ndk` build, Gradle assemble, unit + instrumented tests on emulator (software GPU), 16 KB alignment check |
| `fuzz.yml` | Nightly | libFuzzer targets 30 min each, upload crashes |
| `ml.yml` | Manual/nightly | Parity checks (Rust↔PyTorch↔ONNX), tiny-training smoke test, metrics report |
| `release.yml` | Tag `v*` | Build, sign, SBOM, notices, upload to draft GitHub Release / stores; staged rollout |
| `ios.yml` (later) | Tag + nightly | macOS runner, XCFramework, TestFlight upload |

Rules: pin third-party actions by commit SHA; least-privilege `permissions:`; cache with `sccache`/`Swatinem/rust-cache`; secrets only in protected environments; forks cannot access secrets.

## 3. Reproducible builds

- `rust-toolchain.toml`, `Cargo.lock`, Gradle version catalogs + lockfiles, `package-lock.json`/`pnpm-lock.yaml`, `uv.lock`/`requirements.lock`.
- LibRaw pinned submodule SHA; ORT version pinned; model files by sha256 in manifest.
- Builds produce SBOM (CycloneDX) and a `build-info.json` (git SHA, toolchain versions, pipeline/model versions).

## 4. Code signing & trust

### Windows
Options (pick with the human; verify eligibility and current rules at purchase time):
1. **Microsoft Store (MSIX)** — Store signs the package; avoids SmartScreen reputation issues; requires Partner Center account.
2. **Azure Trusted Signing** — cloud signing with managed certs; availability depends on country/entity eligibility — **verify**.
3. **OV/EV code-signing certificate** from a CA — private keys must be on hardware/HSM or cloud-HSM signing service; integrate via CI signing tool (e.g., signtool with cloud KSP / `azuresigntool`-style). EV historically gave faster SmartScreen reputation; verify current behavior.
All binaries (app, decoder helper, DLLs, installer, updater) signed + RFC 3161 timestamped. Pre-release: scan with Defender and submit false-positive reports if needed.

### Android
Play App Signing (Google holds app signing key, we keep upload key offline/secure). Debug/release signing configs separated. 

### iOS (later)
Apple Developer Program, distribution certificate + provisioning via App Store Connect API key in CI.

### Updater/model manifests
Ed25519 keypair; private key in KMS/HSM; public key embedded; rotation plan documented; rollback protection via monotonically increasing manifest version.

## 5. Release process

1. Freeze → run full `just ci`, extended fuzz (2 h), device lab benchmarks, manual QA (docs/09 §9).
2. Verify legal checklist (docs/10): notices regenerated, licenses screen, privacy docs, store forms.
3. Tag `vX.Y.Z` → `release.yml` builds artifacts, signs, generates SBOM and release notes.
4. **Staged rollout:** Windows direct download via update channel `beta → stable` (5% → 25% → 100% over days); Play staged rollout 5/20/100; monitor crash-free rate (≥ 99.5%) and fallback rates.
5. Rollback plan: keep last 3 versions available; updater can pin; Play halt rollout.
6. Post-release: triage feedback, update known issues, plan patch release (hotfix branch from tag).

## 6. Environments and secrets

| Secret | Where | Notes |
|---|---|---|
| Windows signing credentials | CI protected environment / cloud signing | Never on dev machines |
| Play upload key + service account | CI protected environment | Rotate yearly |
| Updater private key | KMS/HSM | Two-person rule if team grows |
| Sentry DSN / PostHog key | Build-time env | Public keys but gate by consent |
| Dataset bucket creds | Only ML runners | Read-only for training jobs |

## 7. Observability in production (opt-in only)

Crash reports (Sentry, minidumps scrubbed), aggregate metrics (docs/06 §9): crash-free rate, fallback-to-CPU rate, ML fallback rate, latency percentiles by device class. Dashboards and alert thresholds: crash-free < 99%, GPU fallback > 15%, ML fallback > 10%.

## 8. Support & operations

Issue templates (bug, crash, feature), reproducible bug-report bundle generator (opt-in, scrubbed, no image unless user attaches), `docs/RUNBOOK.md` for incident handling (bad model release → disable via manifest, bad update → halt rollout).
