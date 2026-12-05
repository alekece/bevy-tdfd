# Review Guide

Use this rubric for the [code review stage](WORKFLOW.md#code-review). Compare the diff with the issue and any
accepted design. Inspect affected callers, edge cases and the [engineering conventions](AGENTS.md). Check whether
the evidence distinguishes the requested behavior from the previous behavior, and say what remains unverified.

## Findings

Give each finding a location, concrete evidence and what would resolve it. Reproduce it when practical or trace the
input, state or ordering to the failure. Say whether it is confirmed or a hypothesis. Don't block on an unsupported
hypothesis, a design preference, or unrelated cleanup.

- **Important:** an introduced defect or unmet requirement that must be fixed before merge.
- **Nit:** a non-blocking, actionable improvement; omit pure preferences.
- **Pre-existing:** a real issue the change didn't introduce; report it separately, not as a blocker.

Name the failure mode, not only the line. On re-review, say which earlier findings are resolved or still open; new
findings should come from the revised patch.

## Risk levels

Classify actual changed files, not the issue, PR text or a classifier's recommendation. The highest applicable
level wins, including when author and reviewer assessments differ. If unsure, choose the higher level.

- **High (sensitive):** `.github/` (including CI, ownership and permissions), dependency manifests and lockfiles,
  `WORKFLOW.md`, `REVIEW.md`, agent instructions and skill/config directories at any depth (including `AGENTS.md`,
  `CLAUDE.md`, `.agents/`, `.claude/`, `.codex/`), and save-data formats once they exist. Also treat credential,
  security and release-policy changes as sensitive regardless of path. Require explicit human sign-off.
- **Low:** only when all changes are to `README.md`, ordinary documentation under `docs/`, test-only changes, asset
  credits, or art/audio files. Embedding changes to runtime code in a test patch does not make them low risk.
- **Medium:** everything else, including gameplay code, shaders and balance data. Changes to `docs/GDD.md`,
  `docs/superpowers/specs/` and `docs/adr/` are at least medium and need the maintainer's explicit sign-off.

See [observe-only approvals](WORKFLOW.md#approvals-observe-only) for how to report readiness. Actual rules are
authoritative for every risk level.
