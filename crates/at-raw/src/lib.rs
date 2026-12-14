//! RAW decoding (docs/02 §1, docs/01 D2).
//!
//! Responsibilities:
//! - `RawBackend` — the trait every decoder implements.
//! - `LibRawBackend` — LibRaw via our own `libraw-sys` bindings (P0-7), with
//!   demosaic packs **disabled** (they are GPL) and a build-config test that
//!   asserts it.
//! - `NativeBackend` — own Bayer path, Phase 7, enabled only after parity passes.
//!
//! This crate is one of the three allowed to contain `unsafe` (FFI boundary).
//! Every `unsafe` block carries a `// SAFETY:` comment, and the wrapper returns
//! `Result` — it never panics across FFI (CLAUDE.md §5b, §6 rule 7).
