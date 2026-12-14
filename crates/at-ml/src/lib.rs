//! ML inference for parameter prediction (docs/05).
//!
//! Responsibilities:
//! - `Predictor` — the trait that hides the runtime.
//! - `OrtPredictor` — ONNX Runtime (`ort`), DirectML on Windows,
//!   XNNPACK/CPU on Android, CoreML on iOS; `TractPredictor` as the pure-Rust
//!   fallback that must keep compiling in CI (docs/01 D5).
//! - Model manifest loading with sha256 verification; a `pipeline_version`
//!   mismatch disables ML and falls back to classical auto with a visible
//!   diagnostic — never a crash (docs/02 §9).
//! - Feature extraction that must match the Python side within 1e-4 (P3-6).

#![forbid(unsafe_code)]
