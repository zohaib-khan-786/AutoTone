//! The public engine API (docs/02 §3, §5, §8).
//!
//! This is the **only** crate UIs (desktop, Android, iOS, CLI) may use.
//! Responsibilities:
//! - `Engine` / `Session` lifecycle: open an image, analyze, suggest, render
//!   preview, export, serialize to a sidecar.
//! - Edit state machine: per-parameter `Auto | Overridden | Locked`, auto
//!   strength, undo/redo (docs/02 §5).
//! - Caches (proxy pyramid, stage outputs) and cancellation with latest-wins
//!   preview semantics.
//!
//! Invariants:
//! - all public functions are panic-free and return typed errors;
//! - **all slider math lives here** — UIs never re-implement tone/color math
//!   (CLAUDE.md §6 rule 5);
//! - same input + adjustments + `PIPELINE_VERSION` ⇒ identical output.

#![forbid(unsafe_code)]
