---
name: ship
description: >-
  Take the work in the current branch to an open pull request and get it reviewed: commit the pending changes, push,
  open the PR from the repository's template, and ask for a fresh review. Use for "ship it", "open a PR for this",
  or "push and PR my changes".
---

# Ship the current work

Take what is in the current worktree to an open pull request, ask for a review, then stop. What comes back belongs
to the `steward` skill.

## Before committing

- Show `git status` and commit only the files that belong to the change. Leave out anything that looks like a secret
  and rule files (CI workflows, `CODEOWNERS`, agent instructions, `REVIEW.md`, approval policies, skills) unless the
  user asked for them in this session. Say what you left out.
- On the default branch, create a branch named as the repository's agent instructions say.
- Run the cheap checks those instructions list for the change, such as format, lint and targeted tests. Fix what fails
  or stop and report it; don't open a PR on a failure you can already see. Never report a check you didn't run.

## Open the pull request

Commit with a message that says what changed and why, then push without force. Open the PR against the default
branch with the repository's PR template: the linked issue, what changed, the verification you performed and its
result, the risk and how to revert. Open it ready for review, or as a draft only when essential verification is
missing, saying what would make it ready. When the branch already has a PR, push to it and update its description.

## Hand off

Ask for a review with the `code-review` skill in a fresh session or subagent; never review your own work. Then stop,
or, when asked to keep watching, handle each event on the PR with the `steward` skill.

## Summary

One line: the PR URL, its head commit, the checks you ran, and what is left.
