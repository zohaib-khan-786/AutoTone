---
name: Perf Profiler
description: Run benchmarks, compare against the committed baseline, and propose fixes for performance regressions. Use when "just bench" is mentioned, when touching hot paths, when a performance budget in CLAUDE.md §8 is at risk, or when asked about speed, latency or memory.
---

# Perf Profiler

Budgets are hard gates: `CLAUDE.md` §8 and `docs/09-TESTING-BENCHMARKS.md` §6.

## Workflow

1. Run `just bench` (criterion + regression gate).
2. Compare against the committed baseline file; report every benchmark with change vs baseline, not only failures.
3. Classify regressions:
   - **Real regression** (> 10% on a hot path): investigate.
   - **Noise** (< 10%, overlapping confidence intervals): say so, do not "fix" it.
   - **Budget breach**: measure against the absolute budget in `CLAUDE.md` §8, even if no regression.
4. Profile before optimizing: criterion `--profile-time`, or a flamegraph if the crate has one. Never propose an optimization without a measurement that names the hot function.
5. Check the common traps from `CLAUDE.md` §9 for this area: allocations in hot loops, per-pixel allocations, preview running at a different pixel scale than export, blocking calls on UI threads, buffers not pooled.
6. Propose the smallest change that recovers the budget, with expected effect and how it will be re-measured.

## Report

Table of: benchmark, baseline, current, delta %, budget, verdict. Then the diagnosis (function/line), the proposed fix, and the re-measure command. If a budget cannot be met without a scope change, stop and escalate to the human (docs/13 §7).
