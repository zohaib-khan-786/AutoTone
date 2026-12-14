# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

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
