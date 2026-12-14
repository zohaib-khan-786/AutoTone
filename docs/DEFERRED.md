# Deferred work

Every `DEFERRED(<id>)` string printed by the `justfile` is listed here with
why it is deferred and what unblocks it. This file exists because the repo has
no remote yet, so issues cannot be opened (docs/13 §1, CLAUDE.md §6 rule 10).

**When a GitHub remote exists:** convert each entry below into an issue,
reference the issue number in the `DEFERRED(...)` string, and delete the row.
Until then, roadmap task IDs stand in for issue numbers.

| ID | Deferred item | Where it shows up | Unblocked by |
|---|---|---|---|
| P0-4 | CI skeleton (`ci.yml` with caching, SHA-pinned actions) | roadmap Phase 0 | **Blocked on the human creating a private GitHub remote** (approved deviation: P0-4 is skipped for now and the rest of Phase 0 continues; logged here and in CHANGELOG.md) |
| P0-8 | `testdata/` corpus fetch + git-lfs | `just setup` | human drops sample RAWs into `testdata/` (NEF/CR3/ARW/DNG/RAF for P0-7) |
| P2-1 | WGSL has no `cbrt`; the OKLab shader needs a **sign-preserving `pow(x, 1/3)`** (`copysign(pow(abs(x), 1/3), x)`) instead of `at-color`'s `f32::cbrt` | `at-gpu` OKLab stage | implement + parity-test the sign-preserving pow in the WGSL port (CPU-vs-GPU parity, docs/09 §2) |
| P0-8 | Parity harness (CPU-vs-GPU, Rust-vs-PyTorch) | `just parity` | `at-pipeline-ref` + `at-gpu` stages (P1-2, P2-1) and `ml/` (P3-2) |
| P0-8 | Golden-image harness | `just golden` | `at-pipeline-ref` stages (P1-2) |
| P1-9 | Criterion benchmarks + regression gate | `just bench` | first stages to benchmark (P1-2) |
| P2-4 | `eslint` for `apps/desktop` | `just lint` | desktop app scaffold |
| P2-4 | Tauri desktop app | `just desktop` | desktop app scaffold |
| P4-2 | `ktlint` for `apps/android` | `just lint` | Android app scaffold |
| P3-1 | `just ml-test` (pytest) | `just test` | `ml/` project scaffold |
| P3-1 | Pin `ml/` to Python **3.12 or 3.13** via `uv` (`requires-python`), verify PyTorch wheels exist — the machine currently has Python 3.15.2, which PyTorch wheels may not cover | decision 2026-12-14 | P3-1 scaffold |
| P0-7 | Pre-generated `libraw-sys` bindings + regeneration script, so dev machines and CI never need libclang/LLVM | decision 2026-12-14 | P0-7 |
| P0-7 | Verify MSVC Build Tools are installed (LibRaw compiles through `cc`) | decision 2026-12-14 | P0-7 |
