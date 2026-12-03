---
name: audit
description: >-
  Review code already on main for bugs, refactors and missing tests, open issues with evidence, and post a weekly
  summary of how PRs went. Use for "audit", "review the codebase", "find bugs in main", "how are PRs going", or on a
  daily /every loop.
---

# Audit the code on main

Make one pass, then stop with a short summary. Open issues and comments; never write code, propose features or change
game direction. Deciding what to build stays with the maintainer.

## Record the pass

Each pass is logged on the open issue labeled `audit`. If it is missing, or older than a week, write the
[weekly summary](#weekly-summary) first; it closes the old issue and opens the next. When the pass ends, comment on
that issue with the area reviewed and the issues opened, even when there were none.

## Review one area

Pick the area least recently audited according to the current summary and its pass comments: one cohesive part of
the repository, such as a module or the CI and agent files. Reuse an area name already in the summary; a part not
listed yet counts as never audited. Review it in a worktree under `.worktrees/` on `origin/main` against the
[engineering standards](../../../AGENTS.md#rust-and-bevy-principles):

- bugs: a concrete input, state or ordering that gives a wrong result;
- refactors the standards call for, where the code would be clearly simpler or safer;
- game rules and invariants without a test.

Open an issue only for a finding worth fixing now, with the file and line, the evidence, whether it is confirmed or a
hypothesis, and the outcome a fix should reach. Label it `bug` or `enhancement`. Check open and closed issues first:
skip a duplicate, and skip a kind of finding the maintainer closed as not planned. Open at most three issues per
pass. Leave the GDD's later stages alone, and leave design questions to the maintainer.

## Weekly summary

Close the previous `audit` issue and open a new one covering the agent PRs merged since:

- **wait:** hours from ready for review (the `ready_for_review` event, or creation if it never was a draft) to the
  maintainer's approval;
- **rounds:** pushes after the PR was ready, not counting merges of `main`;
- **outcome:** approved as is, approved after asking for changes, reverted, or followed by a `bug` issue that names
  the PR;
- the observe-mode answer from its Risk section next to that outcome;
- every area with the date it was last audited, carried over from the previous summary and updated from this
  week's pass comments.

When 10 merged agent PRs have an observe-mode answer, say whether low-risk approvals could be loosened. Recommend it
only if at least five of those PRs were answered "would not need the maintainer" and none of them was approved after
changes, reverted or followed by a bug; otherwise list the counterexamples or say that evidence is still too thin.

## Summary

One line per issue opened and the area covered. If nothing was worth opening, say so in one line.

## Gotchas

- The `audit` label may not exist yet; create it with `gh label create`.
- A finding in code changed by an open PR belongs on that PR, not in a new issue.
- Agent PRs are those not authored by the code owner in `.github/CODEOWNERS`. Flag one whose Risk section has no
  observe-mode answer, only the template's hint or nothing, instead of leaving it out.
