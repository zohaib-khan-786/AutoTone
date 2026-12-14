# 13 — Agent Workflow (how Claude Code should work in this repo)

## 1. Task loop

1. **Pick** the next unchecked task in `docs/12-ROADMAP.md` (respect phase order).
2. **Read** only the specs it references. Restate acceptance criteria in the PR description.
3. **Plan** in ≤ 10 bullets: files touched, tests to write, risks. For tasks ≥ M effort, write the plan to `docs/plans/<task-id>.md` first and commit it.
4. **Tests first** for math, state machines, parsers.
5. **Implement** in small commits (Conventional Commits, e.g. `feat(pipeline-ref): add highlights/shadows stage`).
6. **Verify:** `just ci`; for pixel changes also `just golden` and visually inspect diff images; for perf-sensitive code `just bench`.
7. **Document:** update the relevant spec if behavior changed; add ADR if a decision changed; update `CHANGELOG.md`.
8. **Report:** summarize what changed, test evidence (commands + results), open questions, and the next task.

## 2. Rules of engagement

- Prefer **small PRs** (< ~600 changed lines excluding generated files/goldens).
- Never merge with failing checks; never disable a test to get green (fix or file an issue with justification and owner).
- Never invent constants silently: document origin (paper, calibration experiment, tuned on corpus subset) in a comment and in the spec's change log.
- Do not "improve" the spec by editing numbers without evidence. Attach before/after metrics.
- If a library API differs from what the docs assume, read its current docs/source, adapt, and note it in the ADR/pins file.
- Keep unsafe code minimal and isolated; every `unsafe` has `// SAFETY:`; FFI wrappers return `Result`, never panic.
- All user-visible strings go through i18n; no hard-coded English in components after Phase 2.

## 3. PR template (`.github/pull_request_template.md`)

```
## What / Why
## Task ID(s)
## Acceptance criteria (copy from roadmap) — checked
## Evidence
- [ ] just ci
- [ ] just golden (diffs reviewed) / PIPELINE_VERSION bumped (if pixels changed)
- [ ] just bench (no regression > 10%)
- [ ] Docs/ADR updated
- [ ] just deny / notices regenerated (if deps changed)
## Risks / Follow-ups
```

## 4. Review checklist (self-review before requesting human review)

**Correctness:** identity at neutral; ranges clamped; NaN-free; scale independence (docs/03 §2); both source kinds handled.
**Parity:** CPU-ref ↔ GPU ↔ PyTorch tests updated; tolerance unchanged.
**Performance:** no allocations in hot loops; buffers pooled; no blocking calls on UI threads.
**Security:** untrusted-input paths fuzzed; size limits; no panics across FFI.
**Legal:** new deps approved/licensed; no copied GPL code; no vendor names.
**UX:** state machine invariants; undo/redo; accessibility labels.

## 5. Suggested Claude Code project config

- `.claude/settings.json`: allow `cargo`, `just`, `git`, `npm/pnpm`, `gradlew`, `uv/pip`, `python`; deny network tools except package registries; deny writes outside the repo; require confirmation for `git push`, `rm -rf`, and anything touching signing keys.
- **Hooks:** pre-commit `just fmt-check` + `just lint`; pre-push `just test`; post-edit hook running `cargo check` on touched crates.
- **Suggested subagents** (`.claude/agents/*.md`):
  - `license-auditor` — runs `just deny`, inspects new dependencies/licenses, flags GPL/LGPL/unknown, checks LibRaw config.
  - `parity-checker` — runs CPU/GPU/PyTorch/ONNX parity suites and summarizes deltas.
  - `perf-profiler` — runs benches, flamegraphs, compares with baseline, proposes fixes.
  - `image-reviewer` — renders goldens/diffs on the corpus and summarizes visual regressions (halos, banding, color shifts) with side-by-side images.
  - `docs-keeper` — keeps specs, ADRs, and CHANGELOG in sync with code.
- Keep `CLAUDE.md` short; link to docs rather than pasting them.

## 6. ADR template (`docs/adr/NNNN-title.md`)

```
# NNNN — Title
Status: proposed | accepted | superseded by NNNN
Date: YYYY-MM-DD
## Context
## Decision
## Alternatives considered (with pros/cons)
## Consequences (positive, negative, follow-ups)
```

## 7. Escalation: stop and ask the human when

- A stack decision, license, dataset source, or legal rule would change.
- A budget (perf/memory/size) cannot be met without scope change.
- Test data or devices needed are unavailable.
- A spec constant must change by more than ±30% to pass its gate.
- Anything involving credentials, signing keys, store accounts, payments, or telemetry scope.
- You discover a likely IP/licensing issue (e.g., code resembling GPL sources, dataset terms forbidding commercial use).

## 8. Definition of "production-ready" for this project

Feature complete for the phase, tested at all layers in docs/09, fuzzed where applicable, budgets met on lab hardware, legally clean (docs/10), documented, signed (where applicable), observable (opt-in), reversible (rollback), and accessible. Prototype shortcuts do not merge to `main`.
