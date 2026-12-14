# AGENTS.md

> **Read `CLAUDE.md` first.** It is the single source of truth for what we are
> building, the doc read order (`docs/00` … `docs/13`), coding conventions and
> the decide-vs-ask boundary. Then follow `docs/13-AGENT-WORKFLOW.md` (task
> loop, PR template, review checklist, escalation) and work from
> `docs/12-ROADMAP.md`.
>
> This file exists only because the tooling prefers `AGENTS.md` over
> `CLAUDE.md`. **`CLAUDE.md` is canonical** — never edit a rule here that
> differs from it; change `CLAUDE.md` instead.

## Non-negotiable rules (verbatim from CLAUDE.md §6 — always in force)

1. **Legal:** no GPL/AGPL/LGPL-static code in shipped binaries except as
   allowed in docs/10. `just deny` must pass. Never copy code from
   RawTherapee, darktable, Magic Lantern, Nikon Hacker, CHDK, or any firmware
   dump. Algorithms from papers are fine; implement them yourself.
2. **No vendor naming** in code identifiers exposed to users, UI strings,
   presets or docs shipped to users.
3. **Privacy:** images never leave the device unless the user explicitly opts
   in per image. Telemetry is opt-in and contains no pixels, filenames or GPS.
4. **Determinism:** same input + same `Adjustments` + same `pipeline_version`
   ⇒ identical output on the same backend; across backends within the
   tolerances in docs/09.
5. **One source of truth:** all slider math lives in the engine. UIs never
   re-implement tone/color math.
6. **Scale-independent parameters:** spatial radii are defined relative to
   image size (docs/03 §2), so preview matches export.
7. **Untrusted input:** every decoder path is fuzzed; panics must never cross
   FFI; no `unwrap()` outside tests.
8. **Tests first for math:** every pipeline stage ships with unit tests, a
   PyTorch/NumPy parity fixture (where differentiable) and a golden image.
9. **No silent behavior changes:** changing any pixel output bumps
   `PIPELINE_VERSION` and regenerates goldens in the same PR.
10. **Production quality only:** no TODO stubs on the main path, no prototype
    shortcuts left in merged code. Deliberate deferrals go in
    `docs/DEFERRED.md` and a `// DEFERRED(<id>):` comment.

## Asking the human to resolve a spec conflict

When the docs contradict each other, or a summary of the docs contradicts the
docs, and the answer changes code:

1. **Quote the file path and the exact lines verbatim.** Copy the text as it
   appears in the file, with its line numbers, for *every* side of the
   conflict. Never paraphrase, never reformat, never reproduce a table from
   memory.
2. **Say where the quote came from** — `docs/03-IMAGE-PIPELINE-SPEC.md:105`,
   not "the pipeline spec".
3. **If you cannot produce a verbatim quote, you have not read the file.**
   Read it and quote it, or say plainly that the passage does not exist.
   Inventing a plausible-looking table or list is a correctness bug, not a
   style slip: the human answers the question they are given, and a fabricated
   premise gets a fabricated decision baked into an ADR.

This applies to roadmap work, ADRs, and any question asked through the
`question` tool. The same rule covers numbers: ranges, constants and
formulae come from a quoted line, not from a summary of one.

## Definition of done

See `CLAUDE.md` §7: roadmap acceptance criteria met and checked off, `just
ci` passes, pixel changes bump `PIPELINE_VERSION` + regenerate goldens,
benchmarks within budget, docs/CHANGELOG updated, `just deny` clean.
