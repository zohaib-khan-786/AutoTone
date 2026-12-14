//! Build/packaging crate for the pinned LibRaw submodule (P0-7).
//!
//! This crate exists so that the C++ build is isolated from the engine code:
//! `build.rs` compiles the vendored LibRaw tree plus a narrow C shim
//! (`shim/at_libraw_shim.cpp`), and links both into the final binary.
//!
//! There are **no bindings here**. Docs/adr/0003 explains why we do not use
//! bindgen (no libclang on the build machines, and the LibRaw C structs are an
//! unstable ABI): the shim exposes a small, hand-written C surface instead.
//! The matching `extern "C"` declarations and the safe wrapper live in
//! `at-raw`, which is allowed to contain `unsafe` (CLAUDE.md §5b).

#![forbid(unsafe_code)]

/// LibRaw version this build is pinned to (docs/adr/0000-toolchain-pins.md).
pub const LIBRAW_PINNED_VERSION: &str = "0.22.3";
