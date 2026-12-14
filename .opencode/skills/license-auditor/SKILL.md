---
name: License Audit
description: Audit dependency licenses and legal compliance for this repo. Use after adding or upgrading any dependency, before finishing a task that changes Cargo.toml/pyproject.toml/package.json, when running "just deny", or when asked about licensing, GPL, LGPL, CDDL, LibRaw config or third-party notices.
---

# License Auditor

Legal rules live in `docs/10-LEGAL-LICENSING-PRIVACY.md`. This skill operationalizes them.

## Workflow

1. Run `just deny` (cargo-deny: licenses, advisories, bans). It must be green.
2. Diff dependencies since the last commit: `git diff HEAD -- '**/Cargo.toml' '**/pyproject.toml' '**/package.json'`.
3. For every new or changed dependency check:
   - License is allowed by `deny.toml` and `docs/10`. `MIT`, `Apache-2.0`, `BSD-2/3-Clause`, `ISC`, `Zlib`, `Unicode-DFS`, `CC0`, `Unlicense`, `OpenSSL` (Apache-2.0 linkage) are the expected set.
   - **Reject GPL, AGPL.** LGPL is only acceptable per `docs/10` (dynamic linking on Windows/Android); flag it for human review rather than silently accepting.
   - Unknown or non-standard license text => stop and ask the human.
4. Confirm no vendored/copied source resembles GPL projects (RawTherapee, darktable, CHDK, Magic Lantern, any firmware dump). Algorithms from papers are fine only if implemented from the paper, not lifted from another codebase.
5. If LibRaw is touched, verify build config: demosaic packs **OFF** (they are GPL), `USE_ZLIB` + `USE_JPEG` ON, OpenMP off for mobile. Check `third_party/libraw` build flags in the crate `build.rs`.
6. Regenerate notices when deps changed: `just notices` (cargo-about) => `THIRD_PARTY_NOTICES.md`, and verify it is committed.
7. Grep for camera-vendor names in user-visible strings, preset names and shipped docs (rule: never Nikon/Canon/Sony/Fujifilm/... in identifiers exposed to users, UI strings, presets or user-facing docs).

## Report

List: dependency, version, license, where it is used, verdict (ok / needs human review / blocked). End with `just deny` output summary and whether notices were regenerated.
