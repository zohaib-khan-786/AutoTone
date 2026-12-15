---
status: Accepted
---

# ADR 0005: Pipeline version separation from ML contract

## Context

`pipeline_version` was embedded in `param_order.json` alongside the ML parameter order contract. When pixel-output changes bumped `PIPELINE_VERSION` (e.g., 0.1.0 → 0.2.0 → 0.3.0 → 0.4.0), the ML contract file churned unnecessarily, even though the parameter order, ranges, and ML output mapping did not change.

## Decision

Remove `pipeline_version` from `param_order.json`. The version lives only in `crates/at-types/src/pipeline.rs` as `pub const PIPELINE_VERSION: &str`.

The sidecar still carries `pipeline_version` (from `PIPELINE_VERSION`) so saved edits record which pixel pipeline produced them. The ML contract (`param_order.json`) now contains only:
- `param_order`: the 17 continuous slider names in fixed order
- `params`: index, name, min, max, neutral, unit, description for each
- `ml_output`: names and indices of the 10 ML output parameters
- `ranges_outside_param_order`: look_strength, rotate

## Consequences

- `param_order.json` changes only when the ML contract changes (parameter added, removed, reordered, or range changed).
- `PIPELINE_VERSION` bumps no longer touch the ML contract file.
- Python reads `param_order.json` for the parameter list; it does not need the pipeline version from that file.
- Tests updated: `param_order_json_parses_and_agrees` no longer asserts `pipeline_version` in the JSON. `pipeline_version_is_semver` still validates the constant.
