# 0001 — Parameter order and the Rust↔Python ML contract

Status: accepted
Date: 2026-12-14

## Context

`docs/02` §4 states that `to_normalized() -> [f32; N]` maps to `[-1, 1]` with
the "exact order fixed in `PARAM_ORDER`, shared with Python via generated
JSON", but **never gives the list or the value of N**. `docs/05` §4 describes
ParamNet's outputs per parameter without enumerating them, and `docs/06` §2's
UI grouping mentions Clarity and Noise luma/chroma, which the `Adjustments`
sketch in `docs/02` §4 does contain but no prose ever ties together.

Getting this wrong is cheap to fix today and expensive after `ml/` exists: the
order is a cross-language contract, an ONNX output layout, and a sidecar field
order. It had to be pinned before the first parameter landed.

Two further ambiguities were settled in the same round of decisions, because
`at-types` cannot exist without them:

- `temperature`: `docs/03` §B2 defines the stage math as
  `temperature ∈ [-100, 100] ↔ ±60 mired`, and `docs/04` §3 step 6 says
  auto-WB outputs `temperature` "via inverse of docs/03 §B2 mapping". There is
  **no ranges table** anywhere in `docs/`; the only ranges in the specs are the
  inline comments on the `Adjustments` sketch in `docs/02` §4, which agree with
  `[-100, 100]`.
- `clarity`, `nr_luma`, `nr_chroma`: present in the sketch but with no prose
  anywhere; ranges taken from the sketch (`[-100, 100]`, `[0, 100]`,
  `[0, 100]`), consistent with `docs/04` §6's "nr_chroma first, nr_luma cap 60".

## Decision

### `PARAM_ORDER` — 17 entries

Every continuous slider scalar in `Adjustments`, in this fixed order:

| # | name | range | neutral |
|---|---|---|---|
| 0 | `exposure_ev` | [-5, 5] EV | 0 |
| 1 | `temperature` | [-100, 100] | 0 |
| 2 | `tint` | [-100, 100] | 0 |
| 3 | `contrast` | [-100, 100] | 0 |
| 4 | `highlights` | [-100, 100] | 0 |
| 5 | `shadows` | [-100, 100] | 0 |
| 6 | `whites` | [-100, 100] | 0 |
| 7 | `blacks` | [-100, 100] | 0 |
| 8 | `vibrance` | [-100, 100] | 0 |
| 9 | `saturation` | [-100, 100] | 0 |
| 10 | `clarity` | [-100, 100] | 0 |
| 11 | `dehaze` | [-100, 100] | 0 |
| 12 | `sharpen_amount` | [0, 150] % | 0 |
| 13 | `sharpen_radius` | [0.3, 3.0] ref-px | 0.8 |
| 14 | `sharpen_detail` | [0, 100] % | 50 |
| 15 | `nr_luma` | [0, 100] % | 0 |
| 16 | `nr_chroma` | [0, 100] % | 0 |

Excluded from `PARAM_ORDER`, and therefore absent from the ML vector:
`look_id` (enum), `look_strength` (look system, not an ML target), `crop` and
`rotate` (geometric, handled separately — see "Geometry lives outside
`Adjustments`" below).

### `ML_OUTPUT_PARAMS` — 10 entries

The ParamNet v1 output set, listed **by name** and exported as
`ML_OUTPUT_PARAM_INDICES` (positions into `PARAM_ORDER`): `exposure_ev`,
`temperature`, `tint`, `contrast`, `highlights`, `shadows`, `whites`, `blacks`,
`vibrance`, `saturation` — indices 0..9.

Sharpen and noise parameters are absent because the differentiable renderer
does not cover them; ParamNet only applies a ±15% residual to the rule-based
values (`docs/05` §4).

### Normalization is anchored at neutral

`to_normalized()` maps `neutral → 0` exactly, rather than mapping the midpoint
of `[min, max]` to `0`. A neutral edit is therefore the all-zero ML vector, so
"no change" is a fixed point for the model. The map is monotone and bijective
onto its image, and `from_normalized()` inverts it. One-sided ranges (where
`neutral` sits on a bound, e.g. `nr_luma` at 0) occupy only the half of
`[-1, 1]` that exists.

### One generated JSON file

`crates/at-types/param_order.json` is produced from the Rust constants by
`just gen-params` and holds `pipeline_version`, `param_order`, the full
`params` array (index, name, min, max, neutral, unit, description),
`ml_output` (names + indices), the two ranges outside `PARAM_ORDER` — each
tagged with its `parent` (`adjustments` or `geometry`) so a consumer knows
which struct to put it in. A test fails if the committed file drifts, so Rust
stays the single source of truth
(CLAUDE.md §6 rule 5) and Python reads the same document.

### Geometry lives outside `Adjustments`

`crop` and `rotate` are **not** fields of `Adjustments`. They are a separate
`Geometry { crop, rotate }` type that the edit state carries alongside its
`Adjustments`.

Why: the sidecar keeps `crop` at the **top level**, not inside `adjustments`
(`docs/02` §10), and `Adjustments` is deserialized with
`deny_unknown_fields` — leaving `crop` in it would mean a sidecar written
either way round fails to load. `Geometry` also has its own range
(`ROTATE_RANGE`, ±5°) and its own `clamp`/`is_neutral`, and neither it nor
its fields appear in `PARAM_ORDER`, so `to_normalized()` is unaffected.

Consequence for the UI: `Reset all` clears both structs; `Adjustments` alone
is what the ML path sees (`docs/05` §4).

### Neutral `sharpen_amount` is 0, and the baseline is a separate stage

`docs/02` §4 originally said the default was the "capture sharpening
baseline". Two constraints force that apart:

- `docs/09` §5 item 1 requires neutral ⇒ identity per stage, and
  `Y' = Y + a·(Y − G_σ(Y))` is the identity only at `a = 0`.
- The capture-sharpening strength depends on the *image* (the blur score,
  `docs/04` §5) and the demosaic backend, so it cannot be a constant default
  of a slider anyway.

**Decision:** the pipeline runs a fixed, internal, always-on
**capture-sharpening baseline stage** whose amount comes from the blur score
and the demosaic backend (docs/03 §E3, docs/04 §5). The `sharpen_amount`
slider is applied **on top of** it and means *additional* sharpening, so
neutral `0` adds nothing and the base render is reproduced exactly.
`sharpen_radius` and `sharpen_detail` keep their documented neutrals; they are
inert while the amount is zero.

Documented in `docs/03` §E3 (two-stage description) and `docs/06` §2 (the
tooltip and numeric field say *additional*, and Reset goes to 0, not to the
auto baseline). The auto rules still *suggest* a value — that suggestion is
the ghost detent, not the neutral point.

## Alternatives considered

- **12 auto params + 3 sharpen params (= 15)** — the count implied by
  misreading `docs/02` §4 as containing a ranges table with an `auto` column.
  No such table exists; rejected against the actual spec.
- **Symmetric `[min, max] → [-1, 1]`** — simpler, but then a neutral edit is
  not the zero vector for any parameter whose neutral is not the midpoint
  (`sharpen_radius`, `sharpen_detail`, `look_strength`), which would make the
  model learn a non-zero target for "do nothing".
- **Deriving `PARAM_ORDER` from struct field order** — invisible, and Rust has
  no reflection to assert it; an explicit list plus a test that every name
  resolves to a field and a range is checkable.
- **Keeping `crop`/`rotate` inside `Adjustments`** — one struct is fewer
  types, but `docs/02` §10 puts `crop` at the sidecar top level and
  `deny_unknown_fields` makes the two layouts mutually unserializable. Rejected
  in favour of a `Geometry` type the edit state carries alongside.

## Consequences

- Positive: the contract is written down in one place, enforced by
  `param_order_matches_struct_and_ranges` and
  `ml_output_indices_point_at_the_right_parameters`, and consumable by Python
  without importing Rust.
- Negative: adding a slider means editing `PARAM_ORDER`, `PARAM_RANGES`, the
  `get`/`set` mapping and regenerating the JSON in one change — four places.
  The tests make forgetting one of them a build failure rather than a silent
  contract break.
- Follow-ups: `ml/` must read `crates/at-types/param_order.json` rather than
  hardcoding positions (P3-1); the ONNX output layout is `ML_OUTPUT_PARAM_INDICES`
  and is covered by a parity test at P3-2; a reordering or rename bumps the
  model `MAJOR` version (`docs/05` §10).
