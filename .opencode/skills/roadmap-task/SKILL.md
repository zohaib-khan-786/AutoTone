---
name: Roadmap Task
description: Start or continue a roadmap task in this repo (Autotone photo engine). Use when asked to "start working", "continue", "pick up the next task", "do Phase N", or when beginning any unit of work tracked in docs/12-ROADMAP.md.
---

# Roadmap Task Loop

This repo has a mandatory task loop. Read `CLAUDE.md` first if you have not; this skill is the operational distillation of `docs/13-AGENT-WORKFLOW.md`.

## Workflow

1. **Pick** the next unchecked task in `docs/12-ROADMAP.md`, respecting phase order. Do not start a phase until the previous phase's exit criteria are met.
2. **Restate acceptance criteria** verbatim from the roadmap row for that task ID. They are the definition of done for the task.
3. **Read only the specs the task references.** Read order and purpose of every doc are in `CLAUDE.md` §2. Do not read the whole spec set for a small task.
4. **Plan in <= 10 bullets:** files touched, tests to write, risks. For tasks of effort M or larger, write the plan to `docs/plans/<task-id>.md` first and commit it before coding.
5. **Tests first** for math, state machines and parsers. Every pipeline stage ships with unit tests, a parity fixture where differentiable, and a golden image.
6. **Implement** in small commits using Conventional Commits (`feat(pipeline-ref): add highlights/shadows stage`, `chore(build): add justfile`).
7. **Verify:** run `just ci`. For pixel changes also `just golden` and visually inspect diff images. For perf-sensitive code run `just bench`.
8. **Document:** update the relevant spec if behavior changed, add an ADR in `docs/adr/` if a decision changed, update `CHANGELOG.md`.
9. **Check the box** in `docs/12-ROADMAP.md` when every acceptance criterion passes.
10. **Report:** what changed, test evidence (command + result), open questions, next task.

## Hard gates

- Never merge/finish with failing checks. Never disable a test to get green; fix it or file an issue with justification.
- Never invent constants silently: document origin (paper / calibration / tuned on corpus subset) in code comment and in the spec change log.
- Any change to pixel output bumps `PIPELINE_VERSION` and regenerates goldens in the same commit.
- `just deny` must pass; no new dependency outside the approval table in `docs/01` without asking the human.
- No user-visible vendor camera names anywhere.

## Escalate (stop and ask) when

A stack decision, license, dataset source or legal rule would change; a perf/memory/size budget cannot be met without scope change; needed test data or devices are unavailable; a spec constant must move more than +-30%; anything touching credentials, signing keys, store accounts, payments or telemetry scope; a likely IP/licensing issue.

## Definition of done

See `CLAUDE.md` §7. The full self-review checklist is `docs/13-AGENT-WORKFLOW.md` §4: correctness, parity, performance, security, legal, UX.
