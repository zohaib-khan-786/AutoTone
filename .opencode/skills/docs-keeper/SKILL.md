---
name: Docs Keeper
description: Keep specs, ADRs, the roadmap and CHANGELOG in sync with code. Use at the end of any task, when behavior or a decision changes, when asked to update docs, write an ADR, or to check whether documentation matches the implementation.
---

# Docs Keeper

Specs in `docs/` are the contract. Code and docs must not drift.

## Workflow

1. Determine what changed in the last task/commit: `git log --oneline -10`, `git diff HEAD~1 --stat`.
2. Update, in this order:
   - **Spec** (`docs/03`, `docs/04`, `docs/05`, `docs/06`, ...): any behavior, formula, range, constant or API described there. Add a change-log line with the date and the task ID.
   - **ADR** (`docs/adr/NNNN-title.md`): required whenever a decision deviates from a spec or stack doc. Template is `docs/13-AGENT-WORKFLOW.md` §6: Status / Date / Context / Decision / Alternatives considered / Consequences. Use the next free `NNNN` number.
   - **`docs/01-STACK-DECISIONS.md`**: update in the same change as any ADR that changes a stack decision.
   - **`docs/12-ROADMAP.md`**: check off acceptance criteria that now pass; do not check a box without evidence.
   - **`CHANGELOG.md`**: user- or developer-visible changes, Keep-a-Changelog style, under Unreleased.
   - **`docs/adr/0000-toolchain-pins.md`**: whenever a pinned tool or crate version changes.
3. Verify the doc claims against reality: run the command or read the code. Do not copy numbers from a spec without checking them.
4. Never silently change a spec number (constant, tolerance, budget). If evidence forces a change, attach before/after metrics and note it as a decision needing human review.

## Report

A checklist of files touched with one line each on why, plus anything you deliberately did not update and why.
