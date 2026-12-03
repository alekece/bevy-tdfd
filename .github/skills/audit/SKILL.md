---
name: audit
description: >-
  Review code already on main for bugs, refactors and missing tests, open issues with evidence, and post a weekly
  summary of how PRs went. Use for "audit", "review the codebase", "find bugs in main", "how are PRs going", or on a
  daily /every loop.
---

# Audit the code on main

Make one pass, then stop with a short summary. Open issues; never write code, propose features or change game
direction. Deciding what to build stays with the maintainer.

## Review one area

Pick the area least recently audited: a plugin, a module under `src/mechanics/`, or the CI and agent files. Earlier
audit issues and summaries say which areas were covered. Review it on an up-to-date `main` against the
[engineering standards](../../../AGENTS.md#rust-and-bevy-principles):

- bugs: a concrete input, state or ordering that gives a wrong result;
- refactors the standards call for, where the code would be clearly simpler or safer;
- game rules and invariants without a test.

Open an issue only for a finding worth fixing now, with the file and line, the evidence, whether it is confirmed or a
hypothesis, and the outcome a fix should reach. Label it `bug` or `enhancement` and add `audit`. Check open and
closed issues first: skip a duplicate, and skip a kind of finding the maintainer closed as not planned. Open at most
three issues per pass. Leave the GDD's later stages alone, and leave design questions to the maintainer.

## Weekly summary

If the last issue labeled `audit-summary` is a week old or missing, open a new one for the PRs merged since then:

- per PR: hours waiting for the maintainer's approval after the PR was ready, fix pushes after the first review, and
  whether it was later reverted;
- the observe-mode answer in its Risk section, next to what the maintainer did: approved as is, asked for changes, or
  reverted;
- the areas audited and issues opened this week.

Once 10 merged PRs have an observe-mode answer, say whether low-risk approvals could be loosened. Base it on whether
every PR the agent called low risk was approved without changes. List the counterexamples.

## Summary

One line per issue opened and the area covered. If nothing was worth opening, say so in one line.

## Gotchas

- The `audit` and `audit-summary` labels may not exist yet; create them with `gh label create`.
- A finding in code changed by an open PR belongs on that PR, not in a new issue.
