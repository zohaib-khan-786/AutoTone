//! UniFFI surface (docs/02 §11).
//!
//! Exposes `Engine`, `Session`, `Adjustments`, `EditAction`, `EditState`,
//! `Suggestion`, `ExportOptions` and the `ProgressListener` / `FrameListener`
//! callbacks to Kotlin and Swift. Platform code is presentation only: state
//! machine and slider mapping stay in `at-engine` (docs/01 D8).
//!
//! This crate is allowed `unsafe` for the FFI boundary only. No panic may cross
//! it: every entry point returns `Result`, and `catch_unwind` is the last
//! resort at the boundary (docs/02 §3).
