//! GPU pipeline (docs/02 §1, §7; docs/01 D3/D4).
//!
//! Responsibilities:
//! - wgpu device management, feature detection and CPU fallback flagging.
//! - WGSL compute shaders mirroring every `at-pipeline-ref` stage.
//! - Buffer pools and a tiling scheduler (tiles ≤ 2048×2048 including halo).
//! - Stage caching keyed by upstream params + stage params + pipeline version.
//!
//! This crate is allowed to contain `unsafe` only if wgpu requires it; keep it
//! minimal, comment every block with `// SAFETY:`, and prefer `wgpu`'s safe
//! API. Parity with the CPU reference is a hard gate (docs/09 §2).
