# Autotone (working codename)

A production-grade **auto and semi-auto photo correction engine**: RAW or JPEG
in, a corrected image out. One tap suggests a full parameter set; every
parameter stays individually overridable and non-destructive.

> Working codename only — the final product name needs a trademark search
> (see `CLAUDE.md`). Never use camera-vendor names in product naming, UI
> strings, preset names or marketing.

## What is in this repository

| Part | Status |
|---|---|
| `crates/` — Rust engine workspace (11 crates) | scaffolded, Phase 0 |
| `apps/` — Windows desktop (Tauri 2), Android (Kotlin) | not started |
| `ml/` — PyTorch training + ONNX export for ParamNet | not started |
| `docs/` — the spec set this codebase is built from | authoritative |

Read `CLAUDE.md` first: it defines the rules, the read order and the definition
of done. The specs in `docs/` are the contract; `docs/12-ROADMAP.md` is the
task list.

## Quick start

```sh
just setup     # toolchain, git hooks, developer tools
just build     # cargo build --workspace
just test      # tests (cargo-nextest when available)
just ci        # everything CI runs, locally
```

Requires `rustup`, `just`, and `sh` on `PATH` (Git for Windows provides it —
add `<Git>\usr\bin` to `PATH` on Windows).

## Layout

```
crates/   at-* engine crates (see docs/02 §1)
apps/     desktop / android / ios front ends
ml/       Python training and export pipeline
tools/    dataset, look-fitting, parity and license scripts
testdata/ small committed samples (git-lfs)
docs/     specs (00–13), ADRs, plans, reports
```

## License

Not yet decided — the project license is a legal decision tracked in
`docs/10-LEGAL-LICENSING-PRIVACY.md` and will be recorded in an ADR before any
release.
