---
name: Parity Checker
description: Run and interpret CPU-vs-GPU and Rust-vs-PyTorch/ONNX numerical parity suites. Use when a pipeline stage or shader changes, when "just parity" is mentioned, when touching at-pipeline-ref / at-gpu / ml ops_torch, or when asked whether outputs match across backends.
---

# Parity Checker

Tolerances are defined in `docs/09-TESTING-BENCHMARKS.md` (§2). Never change a tolerance to make a test pass; that requires human approval and evidence.

## Workflow

1. Identify which layers are affected:
   - CPU reference vs GPU (WGSL) => `just parity` backend parity suite.
   - Rust vs PyTorch (differentiable ops) => Python parity fixtures under `ml/`.
   - PyTorch vs ONNX Runtime => `ml` export parity checks.
2. Run the suites. If the environment lacks a GPU adapter, note the fallback used (lavapipe/software adapter) and say so in the report.
3. Summarize deltas per stage as: stage, metric (max abs diff, mean abs diff, PSNR, or ΔE00), measured value, tolerance, pass/fail.
4. For any failure, localize it:
   - Is the neutral/identity case still exact? (identity at neutral is a hard invariant)
   - Is it NaN/inf or a small numeric drift?
   - Does it scale-depend (radius defined relative to image size, `docs/03` §2)?
   - Does the source-kind branch (RAW vs display-referred JPEG, `docs/03` §3) behave the same on both sides?
5. Propose a fix, do not paper over: rerun the failing stage, re-measure, re-run the full suite.

## Rules

- Parity fixtures and tolerances are updated only with the code change that justifies them, in the same commit.
- If a pixel output changes at all, `PIPELINE_VERSION` must be bumped and goldens regenerated (CLAUDE.md rule 9), even if parity still passes.
- Report both the failing numbers and the pass numbers; a summary of only failures hides regressions elsewhere.
