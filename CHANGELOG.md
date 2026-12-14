# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- **P0-5 follow-ups (human review, 2026-12-14):**
  - `crop` and `rotate` moved out of `Adjustments` into a new `Geometry`
    struct that the edit state carries alongside it. The sidecar already keeps
    `crop` at the top level (`docs/02` §10), and `deny_unknown_fields` made the
    two layouts mutually unserializable. `ROTATE_RANGE` moved with them;
    `param_order.json` now tags each out-of-range entry with its `parent`
    (`adjustments` | `geometry`). `Adjustments` is down to 19 fields.
  - **Capture sharpening is now two stages** (`docs/03` §E3, `docs/06` §2): a
    fixed internal always-on baseline derived from the blur score
    (`docs/04` §5), plus the `sharpen_amount` slider applied on top of it.
    Neutral stays `0`, which now means "add nothing" rather than "no
    sharpening"; the UI copy says *additional* and Reset goes to 0, not to the
    auto baseline.
  - `AGENTS.md`: new rule — when asking the human to resolve a spec conflict,
    quote the file path and the exact lines verbatim for every side, and never
    present a remembered table as if it were read.

### Added

- **P0-6 — `at-color`: colour science foundations** (docs/03 §1):
  - `Chromaticity` / `RgbPrimaries` with `D65`, `SRGB`, `DISPLAY_P3` and
    `REC2020` constants; RGB↔XYZ matrices are **computed** from primaries and
    white (f64 Gaussian elimination, f32 storage) — no matrix is typed from
    memory. Degenerate primary sets return `None` rather than panicking.
  - `Mat3` with f64 adjugate inversion and `distance_from_identity` for tests.
  - OKLab per Ottosson's definition using the **CSS Color 4 recalculated
    M1/M2** (64-bit refit for a consistent reference white — the docs/03 §1
    xy-derived D65; transcribed verbatim, accessed 2026-12-14) plus the
    `OkLch` polar form; inverse matrices are computed from the forward ones
    so both directions are exact inverses. White now lands on a = b = 0 at
    f32 (measured a = 0.0, b = −1.7e-8; Ottosson's original 10-dp constants
    left b ≈ −1.23e-4).
  - sRGB piecewise OETF/EOTF with exact `[0, 1]` endpoints (the power branch
    evaluates to 0.99999994 at 1.0 in f32), non-finite input → 0.
  - Gamut mapping by OKLCH chroma reduction at constant L and h: bisection
    with a documented `GAMUT_EPSILON = 1e-3` and a ≤ 12-iteration budget
    (docs/03 §1, docs/09 §5.8).
  - Numerical note in `oklab.rs`: where an LMS component crosses zero the
    cube root's infinite derivative amplifies f32 XYZ quantisation to ~5e-3;
    the spec's XYZ→OKLab→XYZ round trip is unaffected, and in-gamut colours
    never hit the case (docs/03 §7).
  - 24 tests: Rec.2020 Y row ≈ 0.2627/0.6780/0.0593, published sRGB→XYZ
    matrix, matrix columns reproducing each primary, white → L=1, a=b=0
    (tightened to 1e-6 after the CSS Color 4 matrix switch; was 5e-4 with
    the Ottosson-original constants), Ottosson's published XYZ→Lab pairs,
    sRGB reference OKLab values (tightened to 1e-5; measured worst 4.8e-7,
    was 1.2e-4), round-trip < 1e-5 in both directions (grid + property
    tests), OETF reference values + monotonicity, no NaN/Inf for pixels in
    [−0.1, 100] (docs/09 §5.4), gamut output in [0,1] after OETF and hue
    drift ≤ 2° (docs/09 §5.8), iteration budget, and degenerate primaries.
  - `proptest 1.12.0` (already pinned) as the crate's dev-dependency.

- **P0-5 — `at-types`: core value types** (first real code in the workspace):
  - `Adjustments` with all 21 fields, `clamp()`, `is_neutral()`, `get`/`set` by
    name, serde with `deny_unknown_fields`, and `to_normalized()` /
    `from_normalized()`.
  - `PARAM_ORDER` (17 continuous slider scalars) and `ML_OUTPUT_PARAMS`
    (10, as names + indices into `PARAM_ORDER`) — the Rust↔Python contract.
    Decision recorded in `docs/adr/0001-parameter-order.md`; `docs/02` §4 now
    lists both explicitly.
  - `ParamRange` with `clamp`, `contains`, `to_normalized`, `from_normalized`;
    `PARAM_RANGES` index-aligned to `PARAM_ORDER`. Normalization is anchored at
    neutral, so a neutral edit is the ML zero vector.
  - `param_order.json`, generated from the Rust constants by `just gen-params`
    and verified by a test so Rust stays the single source of truth.
  - `LookId` (Identity/Natural/Vivid/Soft/Mono), `Crop` (with `sanitize`),
    `ImageMeta` (hand-written `Debug` that redacts make, model and datetime),
    `PIPELINE_VERSION`.
  - 21 tests: docs/09 §5 items 3 and 4 (clamp idempotence, exact serde
    round-trip, no NaN/Inf) plus contract tests binding `PARAM_ORDER`, the
    struct fields, `PARAM_RANGES` and the generated JSON together.
  - First third-party dependencies, all from the `docs/01` approval table and
    pinned exactly: `serde 1.0.230`, `serde_json 1.0.157`, `proptest 1.12.0`
    (rows added to `docs/adr/0000-toolchain-pins.md`).
  - `THIRD_PARTY_NOTICES.md` now lists real crates; `about.toml` gained
    `private = { ignore = true }` so our own `LicenseRef-Proprietary` crates
    are excluded from third-party notices, mirroring `deny.toml`.

- **Test-data corpus for the decode path** (`testdata/`, human instruction
  2026-12-14): nine samples committed through git-lfs — 48,490,639 bytes of
  the 50 MB budget recorded in `testdata/MANIFEST`:
  - raw.pixls.us CC0: Nikon D2H 12-bit lossy NEF, Canon EOS R6 CR3, Sony
    ILCE-7S 14-bit ARW, Fujifilm X-S10 14-bit X-Trans RAF, Google Pixel 4 XL
    phone DNG — each sha256 verified against the checksum the site publishes
    next to the file.
  - files-sample.com CC0: baseline (SOF0, not progressive) 8-bit JPEG,
    1920×1280.
  - libtiff `pics-3.8.0` public domain (`depth/README.txt` states verbatim:
    “These files are hereby placed in the public domain.”): 16-bit RGB TIFF
    (BitsPerSample 16,16,16), 73×43.
  - Derived deterministically from the NEF: a 256 KiB truncated copy and a
    full copy with exactly one bit flipped (byte offset 4096, XOR 0x01) for
    robustness tests — `just corrupt-samples` regenerates and re-verifies
    them against the manifest.
  - `testdata/MANIFEST` pins license, source URL, camera model, byte count
    and sha256 per file; it is the single source of truth for the corpus
    tools and records what was deliberately not fetched (CR2, ORF/RW2/PEF/SRW,
    a photo-sized 16-bit TIFF, progressive/CMYK JPEG).
  - The Samsung SM-G950U phone DNG (18,725,824 bytes) overflows the budget:
    it lives in gitignored `testdata/corpus/`, fetched and checksummed by
    `just setup-corpus` (retry with backoff) and verified offline by
    `just check-corpus`. The raw.pixls.us Samsung SM-G973U entry was
    rejected — its bytes are a JPEG (`FF D8 FF E0`), not a DNG.
  - git-lfs: `testdata/raw/**` tracked in `.gitattributes`; the LFS hook
    blocks merged into `.githooks/` per `git lfs update --manual`
    (`pre-push` keeps `just test` first, then uploads LFS objects).

- **P0-9 fuzz seeds + follow-up confirmations (human instruction, 2026-12-14):**
  - `tools/make_fuzz_seeds.py` derives **25 corrupt variants** from the five
    committed RAWs — header flip (byte 0 XOR 0x01), mid-data flip (byte
    `size/2`), and truncation at 25/50/90% — into gitignored `testdata/fuzz/`
    with a `SEEDS.json` index. Nothing corrupt is committed; `just fuzz-seeds`
    regenerates, `just check-fuzz-seeds` verifies against the sources (which
    are themselves pinned in `testdata/MANIFEST`).
  - `testdata/MANIFEST` now carries the **verbatim license quote** for
    `baseline_1920.jpg`: “CC0 1.0 (Public Domain) Free for personal and
    commercial use, no attribution required.” from
    https://files-sample.com/sample/images/jpg (section headed “Licence”),
    re-verified 2026-12-14.
  - `docs/DEFERRED.md` gained the **binding LFS-in-CI policy** for when
    `ci.yml` lands (P0-4): LFS checkout only in jobs that read `testdata/`,
    `GIT_LFS_SKIP_SMUDGE=1` elsewhere, LFS object cache keyed on the MANIFEST,
    and the **GitHub LFS quota risk** (Free/Pro: 10 GiB storage + 10 GiB
    bandwidth/month, charged to the repo owner for every CI download; $0
    budget blocks LFS for the rest of the month on overage).

### Fixed

- `just notices` rendered HTML-escaped quotes (`&quot;`) inside the Markdown
  license blocks and repeated one `## <license>` heading per distinct license
  text. The template now uses unescaped output and `###` per entry, with the
  crates that ship each text listed underneath.

- Decisions recorded 2026-12-14 (human escalation round, docs/13 §7):
  - **License:** proprietary for now — `license = "LicenseRef-Proprietary"` with
    `publish = false`; the human makes the final call before any public release.
  - **P0-4 skipped for now:** CI skeleton is blocked on a private GitHub remote.
    This is a deliberate deviation from roadmap order, logged here and in
    `docs/DEFERRED.md` (not done silently).
  - **Python for ML:** `ml/` will be pinned to 3.12/3.13 via `uv`, not the
    system 3.15.2 (see `docs/adr/0000-toolchain-pins.md`).
  - `docs/DEFERRED.md` now tracks every `DEFERRED(<id>)` job until a remote
    exists and issues can be opened.
  - `AGENTS.md` added, pointing at `CLAUDE.md` as the canonical instructions.

- Phase 0 foundation (roadmap P0-1, P0-2, P0-3, P0-10):
  - Cargo workspace with all eleven crates from `docs/02` §1 as empty libs
    (`at-types`, `at-color`, `at-raw`, `at-io`, `at-analysis`,
    `at-pipeline-ref`, `at-gpu`, `at-ml`, `at-engine`, `at-ffi`, `at-cli`).
  - Pinned toolchain (`rust-toolchain.toml`), `rustfmt.toml`, `clippy.toml`.
  - `justfile` with every command named in `CLAUDE.md` §5; not-yet-implemented
    jobs print `DEFERRED(<roadmap-task-id>)` instead of failing.
  - `deny.toml` implementing the license policy from `docs/10`.
  - Git hooks (`.githooks/`): pre-commit runs `just fmt-check` + `just clippy`,
    pre-push runs `just test`.
  - Project skills under `.opencode/skills/` implementing the subagents
    suggested in `docs/13` §5.
  - Toolchain pins recorded in `docs/adr/0000-toolchain-pins.md`.

[Unreleased]: https://example.invalid/autotone/compare/HEAD
