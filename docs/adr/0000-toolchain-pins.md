# 0000 — Toolchain pins

Status: accepted
Date: 2026-12-14

## Context

CLAUDE.md §5b requires toolchains and crate versions to be pinned at project
start, with every pin **verified against the current stable release on the
recording date** rather than copied from the spec documents. `rust-toolchain.toml`
makes rustup install an exact compiler, so a bump is always a deliberate,
reviewable change that updates this file in the same PR.

## Decision

Every tool below was run and its version printed on **2026-12-14** on
Windows 10 0.0.19045 (x86_64), and is the version this repository is pinned to.

### Rust toolchain (authoritative: `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`)

| Tool | Pinned version | Recorded from |
|---|---|---|
| `rustc` | `1.100.1` (20ddd0171 2026-11-25) | `rustc --version` |
| `cargo` | `1.100.1` (3acc79c0c 2026-11-05) | `cargo --version` |
| `rustfmt` | `1.11.0-stable` (component of 1.100.1) | `cargo fmt --version` |
| `clippy` | `0.1.100` (component of 1.100.1) | `cargo clippy --version` |
| `rustup` | `1.29.3` (edbc831ce 2026-11-02) | `rustup --version` |
| `rust-toolchain.toml` channel | `1.100.1`, profile `minimal`, components `rustfmt` + `clippy` | file |

Edition: **2024** (`workspace.package.edition`), allowed by "edition 2021+" in
CLAUDE.md §5b. `rust-version` (MSRV) = `1.100`.

### Build and quality tools

| Tool | Pinned version | Installed by | Notes |
|---|---|---|---|
| `just` | `1.59.0` | winget (`Casey.Just`) | recipe shell is `sh` |
| `cargo-deny` | `0.22.3` | `cargo binstall` | config: `deny.toml` |
| `cargo-audit` | `0.23.0` | `cargo binstall` | RustSec advisory DB |
| `cargo-about` | `0.9.3` | `cargo binstall` | config: `about.toml`, template: `templates/notices.hbs` |
| `cargo-nextest` | `0.9.152` (26ebeda79 2026-11-13) | `cargo binstall` | `just test` falls back to `cargo test` if absent |
| `cargo-binstall` | `1.30.0` | prebuilt binary from GitHub releases | used by `just dev-tools` |

### Host tooling (used by later phases, recorded for reference)

| Tool | Version present on the recording machine | Needed by |
|---|---|---|
| `git` | `2.56.0.windows.4` | everything; provides `sh.exe` via `Git\usr\bin` |
| MSVC Build Tools | `19.52.37029` (VS 18 BuildTools, `cl.exe` x64) | P0-7 LibRaw compiles through `cc`; verified 2026-12-14 |
| LibRaw submodule | tag `0.22.3`, commit `cf02d66eb5c19d4e46df7aee0582e47a4918509a` | P0-7 decoding (docs/adr/0003) |
| zlib (vendored C) | `1.4`, `crates/vendored/zlib` (zlib license) | P0-7b `USE_ZLIB` (ADR 0002 A). Verified 2026-12-15: **1.4 (2026-11-04) is current** and fixes [CVE-2026-85091](https://nvd.nist.gov/vuln/detail/CVE-2026-85091) plus other inflate/gzwrite memory-safety bugs that affect 1.3.1/1.3.2. Sources: [release notes](https://github.com/madler/zlib/releases/tag/v1.4), [ChangeLog](https://zlib.net/ChangeLog.txt), [zlib.net](https://zlib.net/). |
| libjpeg-turbo (vendored C) | `3.2.1`, C-only, `crates/vendored/libjpeg-turbo` (BSD-3 + IJG) | P0-7b `USE_JPEG` (ADR 0002 A). Verified 2026-12-15: **3.2.1 (2026-10-27) is current**. It fixes [CVE-2026-75466](https://nvd.nist.gov/vuln/detail/CVE-2026-75466) and a buffer overrun in merged (non-fancy) upsampling with a cropping region that leaves a component plane 1–2 samples wide, per the [3.2.1 release notes](https://github.com/libjpeg-turbo/libjpeg-turbo/releases/tag/3.2.1) and [ChangeLog](https://github.com/libjpeg-turbo/libjpeg-turbo/blob/3.2.1/ChangeLog.md). 2.1.5.1 (2023-02-08) is the last 2.x release and gets no fixes. The release tarball ships `src/wrapper/*`, so the C-only build needs no CMake. |
| `node` | `v26.13.1` | P2-4 desktop (Tauri + Vite) |
| `npm` | `11.20.0` | P2-4 desktop |
| `python` | `3.15.2` present, **not used for ML** | P3-1 ml | Decision 2026-12-14: pin `ml/` to **3.12 or 3.13** via `uv` with `requires-python`, and verify PyTorch wheels exist at P3-1 (wheels lag new Python releases) |
| `winget` | present | tool bootstrap |

### Rust crates

Declared in `[workspace.dependencies]` as exact `=x.y.z` pins (no `^` ranges),
verified against crates.io on **2026-12-14**. All three are on the approval
table in `docs/01` §"Dependency approval table".

| Crate | Pinned version | Added by | License |
|---|---|---|---|
| `serde` (with `derive`) | `1.0.230` | P0-5 `at-types` | MIT OR Apache-2.0 |
| `serde_json` | `1.0.157` | P0-5 `at-types` | MIT OR Apache-2.0 |
| `proptest` (dev) | `1.12.0` | P0-5 `at-types` | MIT OR Apache-2.0 |
| `thiserror` | `2.0.21` | P0-7 `at-raw` | MIT OR Apache-2.0 |
| `cc` (build) | `1.14.0` | P0-7 `libraw-sys` | MIT OR Apache-2.0 |
| `png` | `0.18.1` | P0-7 `at-cli` dump-preview, P0-8 golden harness | MIT OR Apache-2.0 |
| `libfuzzer-sys` | `0.4.13` | P0-9 `fuzz/` (nightly, Linux/macOS only) | MIT OR Apache-2.0 |
| `cargo-fuzz` (tool) | `0.13.2` | P0-9; **not installed on this Windows machine** (libFuzzer needs Linux/macOS) | MIT OR Apache-2.0 |
| `zune-jpeg` | `0.5.15` | P1-1 `at-io` JPEG decode | MIT OR Apache-2.0 OR Zlib |
| `jpeg-encoder` | `0.7.1` | P1-1 `at-io` JPEG encode | MIT OR Apache-2.0 |
| `tiff` | `0.11.3` | P1-1 `at-io` TIFF decode/encode | MIT |
| `kamadak-exif` | `0.6.2` | P1-1 `at-io` EXIF read | BSD-2-Clause |
| `sha2` | `0.11.3` | P1-1 sidecar source hash | MIT OR Apache-2.0 |
| `miniz_oxide` | `0.8.9` | P1-1 PNG `iCCP` inflate/deflate | MIT OR Apache-2.0 OR Zlib |

**Policy:** when a crate from the approval table in `docs/01` is first added,
its version is checked against crates.io at that moment, written as an exact
`x.y.z` in `[workspace.dependencies]`, and this file gets a row in the same PR.
The generated `THIRD_PARTY_NOTICES.md` is refreshed with `just notices` in that
same PR.

## Alternatives considered

- **Pin `channel = "stable"`** — always latest, but silently changes pixel
  output and CI results; rejected because determinism is a hard rule
  (CLAUDE.md §6 rule 4).
- **Leave pins in the specs** — the specs explicitly say not to trust version
  numbers written from memory in the docs (CLAUDE.md §5b); rejected.

## Consequences

- Positive: reproducible builds, `rust-toolchain.toml` auto-installs the exact
  compiler for anyone who clones, and every bump is a visible diff in this ADR.
- Negative: upgrades are manual; a security advisory in a pinned tool requires
  an explicit bump PR.
- Follow-ups: P0-4 pins GitHub Actions by SHA (docs/11 §2); P3-1 pins the
  Python/ML toolchain (uv, torch, onnxruntime) here or in a sibling ADR;
  P0-7 records the pinned LibRaw submodule commit and its `libraw-sys` version
  (done: LibRaw 0.22.3, MSVC 19.52, `cc` 1.14.0).
