# Autotone — task entry points.
#
# Command names are STABLE (CLAUDE.md §5): renaming one requires updating
# CLAUDE.md, docs/13-AGENT-WORKFLOW.md and CI in the same change.
#
# Requirements: rustup, just >= 1.50 and `sh` on PATH.
#   Windows: install Git for Windows and add `<Git>\usr\bin` to PATH (sh.exe).
#   Run `just setup` once after cloning.

set shell := ["sh", "-cu"]
set positional-arguments := true

export RUST_BACKTRACE := "1"

# Show the available recipes.
default:
    @just --list

# ---------------------------------------------------------------------------
# Setup
# ---------------------------------------------------------------------------

# Install toolchains, git hooks and developer tools. Test data lives in
# testdata/ (committed via git-lfs); the overflow corpus is `just setup-corpus`.
setup: toolchain hooks dev-tools
    @echo "setup: OK"

# Install the pinned toolchain and components from rust-toolchain.toml.
toolchain:
    rustup show active-toolchain
    rustup component add rustfmt clippy

# Enable the local git hooks (docs/13 §5): pre-commit = fmt+lint, pre-push = test.
hooks:
    git config core.hooksPath .githooks
    @echo "hooks: core.hooksPath -> .githooks"

# Install cargo developer tools that are missing (uses cargo-binstall).
# Already-installed tools are skipped, so a repeat run needs no network.
dev-tools:
    @command -v cargo-binstall >/dev/null 2>&1 || cargo install cargo-binstall --locked
    @for t in cargo-nextest cargo-deny cargo-audit cargo-about; do \
        if command -v $t >/dev/null 2>&1; then echo "ok: $t"; else echo "installing: $t"; cargo binstall -y $t || exit 1; fi; \
    done

# Fetch the external test corpus (files too large for the 50 MB git budget)
# into testdata/corpus/ and verify every file against testdata/MANIFEST.
# Idempotent: files that already verify are skipped, so a repeat run is cheap.
setup-corpus:
    python tools/fetch_corpus.py

# Verify corpus files without touching the network.
check-corpus:
    python tools/fetch_corpus.py --check

# Regenerate the truncated + bit-flipped RAW fixtures and check them against
# testdata/MANIFEST (deterministic; see tools/make_corrupt_samples.py).
corrupt-samples:
    python tools/make_corrupt_samples.py

# Derive the P0-9 fuzz seeds (header flip, mid-data flip, truncation at
# 25/50/90%) from the committed RAWs into gitignored testdata/fuzz/.
fuzz-seeds:
    python tools/make_fuzz_seeds.py

# Verify the fuzz seeds without rewriting them.
check-fuzz-seeds:
    python tools/make_fuzz_seeds.py --check

# P0-9 smoke run on a stable toolchain: decode/parse every generated fuzz seed
# once (RAW, JPEG/PNG/TIFF, ICC, sidecar). Coverage-guided libFuzzer needs
# nightly + Linux/macOS; see fuzz/README.md.
fuzz-smoke:
    cargo test -p at-raw --test fuzz_smoke -- --nocapture
    cargo test -p at-io --test fuzz_smoke -- --nocapture

# Regenerate the synthetic charts (deterministic, Python stdlib only).
charts:
    python tools/make_charts.py

# Decode every committed RAW at half size into gitignored testdata/previews/.
dump-previews:
    #!/bin/sh
    set -eu
    mkdir -p testdata/previews
    for f in testdata/raw/*.NEF testdata/raw/*.nef testdata/raw/*.CR3 \
             testdata/raw/*.cr3 testdata/raw/*.ARW testdata/raw/*.arw \
             testdata/raw/*.RAF testdata/raw/*.raf testdata/raw/*.DNG \
             testdata/raw/*.dng testdata/corpus/*.dng; do
        [ -e "$f" ] || continue
        case "$f" in *truncated*|*bitflip*) continue;; esac
        cargo run -q -p at-cli -- dump-preview "$f" \
            "testdata/previews/$(basename "${f%.*}").png"
    done

# ---------------------------------------------------------------------------
# Build / test / lint
# ---------------------------------------------------------------------------

# cargo build --workspace
build:
    cargo build --workspace

# Run the Rust test suite (cargo-nextest when available) plus ml unit tests.
test: test-rs ml-test

# Rust tests only. `--no-tests=pass` keeps Phase 0 (no tests yet) green; it is
# a no-op once the first test lands.
test-rs:
    @if command -v cargo-nextest >/dev/null 2>&1; then cargo nextest run --workspace --no-tests=pass; else cargo test --workspace; fi

# Python/ml unit tests (scaffolded in P3-1).
ml-test:
    @echo "DEFERRED(P3-1): ml unit tests — ml/ project not scaffolded yet"

# cargo fmt --check, clippy -D warnings, eslint, ktlint
lint: fmt-check clippy
    @echo "DEFERRED(P2-4): eslint (apps/desktop) — desktop app not scaffolded yet"
    @echo "DEFERRED(P4-2): ktlint (apps/android) — Android app not scaffolded yet"

# Format the workspace in place.
fmt:
    cargo fmt --all

# cargo fmt --check
fmt-check:
    cargo fmt --all --check

# cargo clippy -D warnings
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# Regenerate crates/at-types/param_order.json from the Rust constants.
# Rust is the single source of truth (CLAUDE.md §6 rule 5); a test fails if
# the committed file drifts, so run this after changing PARAM_ORDER.
gen-params:
    AUTOTONE_UPDATE_PARAM_ORDER=1 cargo test -p at-types --test property param_order_json_matches_committed_file

# ---------------------------------------------------------------------------
# Legal / supply chain
# ---------------------------------------------------------------------------

# cargo deny check (licenses, advisories, bans)
deny:
    @if command -v cargo-deny >/dev/null 2>&1; then cargo deny check; else echo "DEFERRED(P0-3): cargo-deny not installed — run 'just setup'"; fi

# cargo audit (RustSec advisories)
audit:
    @if command -v cargo-audit >/dev/null 2>&1; then cargo audit; else echo "DEFERRED(P0-3): cargo-audit not installed — run 'just setup'"; fi

# Regenerate THIRD_PARTY_NOTICES.md from Cargo.lock (cargo-about).
notices:
    @if command -v cargo-about >/dev/null 2>&1; then cargo about generate --workspace -o THIRD_PARTY_NOTICES.md templates/notices.hbs; else echo "DEFERRED(P0-3): cargo-about not installed — run 'just setup'"; fi

# ---------------------------------------------------------------------------
# Image quality gates
# ---------------------------------------------------------------------------

# CPU-vs-GPU and Rust-vs-PyTorch parity suites.
parity:
    @echo "DEFERRED(P0-8): parity harness not built yet (needs at-pipeline-ref + at-gpu)"

# Golden-image tests (tolerance based). Runs the synthetic chart cases.
golden:
    cargo run -q -p at-cli -- golden

# Regenerate the golden images. Pixel-affecting changes also bump
# PIPELINE_VERSION (CLAUDE.md §6 rule 9); the identity P0-8 renderer cannot.
golden-update:
    cargo run -q -p at-cli -- golden --update

# Criterion benchmarks + regression gate.
bench:
    @echo "DEFERRED(P1-9): criterion benchmarks + regression gate not built yet"

# ---------------------------------------------------------------------------
# Apps
# ---------------------------------------------------------------------------

# autotone CLI: just cli -- auto in.NEF out.jpg
# The `--` is required so just does not swallow flags such as --version, but it
# must not reach the binary, so it is stripped here.
cli *ARGS:
    @if [ "${1-}" = "--" ]; then shift; fi; cargo run -p at-cli -- "$@"

# Tauri dev server for the Windows desktop app.
desktop:
    @echo "DEFERRED(P2-4): Tauri desktop app not scaffolded yet"

# ---------------------------------------------------------------------------
# Aggregate
# ---------------------------------------------------------------------------

# Everything CI runs, locally.
ci: fmt-check clippy test deny audit parity golden bench
    @echo "ci: OK"

# Print verification report for the current state
verify-report:
    @echo "--- git status ---"
    @git status -sb
    @echo "--- git log ---"
    @git log --oneline -5
    @echo "--- GitHub Actions run ---"
    @echo "HEAD == origin/main: $([ $(git rev-parse HEAD) = $(git rev-parse origin/main) ] && echo 'yes' || echo 'no')"
    @curl -s https://api.github.com/repos/Autotone/freebuff/actions/runs?per_page=1 | python3 -c 'import sys, json; data = json.load(sys.stdin); runs = data.get("workflow_runs", []); print("run:", runs[0]["id"] if runs else "none", "sha:", runs[0]["head_sha"] if runs else "", "conclusion:", runs[0].get("conclusion", "status") if runs else "")'
    @echo "--- md5 of preview files ---"
    @find testdata/previews/demo -type f | while read -r f; do echo "$f: $(md5sum "$f") $(wc -c "$f")"; done
    @echo "--- neutral checks ---"
    @sh -c 'for f in testdata/previews/*.png; do [ -e "$f" ] || continue; echo "Checking: $f"; cargo run -q -p at-cli -- neutral-check "$f"; done'
    @echo "Report complete"
