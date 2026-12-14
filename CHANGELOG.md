# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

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
