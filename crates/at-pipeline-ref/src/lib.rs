//! CPU reference pipeline (docs/02 §1, docs/03).
//!
//! The single source of truth for pixel math in test form: every stage B1–F5
//! from docs/03 implemented on the CPU with rayon and f32. It serves as
//! - the **oracle** the GPU path is compared against (docs/09 §2), and
//! - the **fallback** when no usable GPU adapter is available.
//!
//! Rules that apply here:
//! - spatial radii are relative to image size (docs/03 §2) so preview == export;
//! - the source-kind branch (RAW vs display-referred JPEG) is handled per
//!   docs/03 §3 — never double tone-map a JPEG;
//! - each stage ships unit tests, a parity fixture where differentiable and a
//!   golden image (CLAUDE.md §6 rule 8).

#![forbid(unsafe_code)]
