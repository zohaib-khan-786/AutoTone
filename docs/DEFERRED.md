# Deferred work

Every `DEFERRED(<id>)` string printed by the `justfile` is listed here with
why it is deferred and what unblocks it. This file exists because the repo has
no remote yet, so issues cannot be opened (docs/13 §1, CLAUDE.md §6 rule 10).

**When a GitHub remote exists:** convert each entry below into an issue,
reference the issue number in the `DEFERRED(...)` string, and delete the row.
Until then, roadmap task IDs stand in for issue numbers.

| ID | Deferred item | Where it shows up | Unblocked by |
|---|---|---|---|
| P2-1 | WGSL has no `cbrt`; the OKLab shader needs a **sign-preserving `pow(x, 1/3)`** (`copysign(pow(abs(x), 1/3), x)`) instead of `at-color`'s `f32::cbrt` | `at-gpu` OKLab stage | implement + parity-test the sign-preserving pow in the WGSL port (CPU-vs-GPU parity, docs/09 §2) |
| P0-8 | Parity harness (CPU-vs-GPU, Rust-vs-PyTorch) | `just parity` | `at-pipeline-ref` + `at-gpu` stages (P1-2, P2-1) and `ml/` (P3-2) |
| P0-8 | Golden-image harness | `just golden` | `at-pipeline-ref` stages (P1-2) |
| P1-9 | Criterion benchmarks + regression gate | `just bench` | first stages to benchmark (P1-2) |
| P2-4 | `eslint` for `apps/desktop` | `just lint` | desktop app scaffold |
| P2-4 | Tauri desktop app | `just desktop` | desktop app scaffold |
| P4-2 | `ktlint` for `apps/android` | `just lint` | Android app scaffold |
| P3-1 | `just ml-test` (pytest) | `just test` | `ml/` project scaffold |
| P3-1 | Pin `ml/` to Python **3.12 or 3.13** via `uv` (`requires-python`), verify PyTorch wheels exist — the machine currently has Python 3.15.2, which PyTorch wheels may not cover | decision 2026-12-14 | P3-1 scaffold |
| P1-7 | ICC gaps: TIFF ICC tags are not read (TIFF is treated as sRGB), and 16-bit export plus dithering are not implemented | `crates/at-io/src/decode.rs` | TIFF tag walk + 16-bit output path (docs/03 §F4/F5) |
| P1-7 | LUT-based ICC profiles (`A2B0`/`mAB`) and CMYK input are rejected with a typed error; only matrix/TRC profiles are applied (ADR 0004) | `crates/at-io/src/icc.rs` | add `lcms2` behind an ADR (FFI, safety boundary, parity test) if a LUT-only profile enters the corpus |
| P1-2 | B2, B3, C2 and C3 are implemented with contracts, checks and CPU-reference goldens; C1 (local tone), C4 (base curve/Look), D1 (vibrance/saturation), E1 (clarity) and E3 (sharpen) are not written yet | `crates/at-pipeline-ref` | C1/C4/D1/E1/E3, each with the same three checks and its own goldens |
| P0-9 | Coverage-guided fuzzing (`cargo fuzz run`) is not available on Windows and needs nightly; the stable smoke runner (`just fuzz-smoke`, 25 seeds) is what runs locally | `fuzz/README.md` | Linux/macOS CI job (P0-4) running 60 s per target, then 30+ min nightly per docs/09 §7 |
| P0-9 | Coverage-guided fuzzing (libFuzzer, nightly, Linux) still needs a CI job; the targets exist and `just fuzz-smoke` runs every seed on stable | `fuzz/README.md` | nightly CI job with 30+ min per target (docs/09 §7) |
| P0-8 | Parity harness skeleton: needs two backends to compare, so it cannot exist before `at-gpu` (P2-1) / PyTorch ops (P3-2). Deviation logged in CHANGELOG: P0-8 shipped the golden harness + synthetic charts *without* `at-pipeline-ref` | `just parity` | `at-pipeline-ref` stages (P1-2) and `at-gpu` (P2-1) |

## LFS in CI — policy implemented by `.github/workflows/ci.yml` (P0-4)

`ci.yml` exists and follows the requirements below, per the human's instruction
of 2026-12-14. docs/11 §2 is the spec source: line 13 lists the jobs, line 21
the caching/pinning rules.

1. **Check out LFS objects only in the jobs that need them.** The default
   (`lfs: false` on `actions/checkout`) everywhere; `lfs: true` only for jobs
   that read `testdata/` (the golden/parity and decode-test jobs). Jobs that
   only lint, deny, or build must never pull the ~48.5 MB sample set.
2. **`GIT_LFS_SKIP_SMUDGE=1`** in every job that does not need the binaries, so
   checkout leaves the 131–133-byte pointer files instead of smudging them.
3. **Cache LFS objects** (e.g. `~/.cache/git-lfs` on Linux, keyed on
   `hashFiles('testdata/MANIFEST')`), so the one job that does need them pulls
   from the cache instead of the network after the first run.
4. **GitHub LFS quota risk:** GitHub Free/Pro includes **10 GiB storage and
   10 GiB bandwidth per month** (docs.github.com/billing, verified 2026-12-14);
   bandwidth is charged to the *repository owner* for every download, including
   GitHub Actions runs — a 48.5 MB sample set costs ~48.5 MB per uncached
   checkout. Storage also charges **every version** of an LFS file in full, so
   re-generating a sample creates a second full-size object. With a $0 budget
   setting, exceeding the quota **blocks LFS for the rest of the calendar
   month** (pushes fail; clones get pointers only). Keep the budget at $0,
   cache aggressively, and if the quota ever gets tight, serve the samples to
   CI from `just setup-corpus` (raw.pixls.us, not GitHub-quota-bound) instead
   of from LFS.
