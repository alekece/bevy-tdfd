---
name: ship
description: >-
  Take the work in the current branch to an open pull request and see it through review: commit, push, open the PR,
  then loop code-review and steward until the review is clean and CI is green, and report what approval it needs.
  Never approves or merges. Use for "ship it", "open a PR for this", or "push and PR my changes".
---

# Ship the current work

Take what is in the current worktree to an open pull request and see it through review. Approving and merging stay
with people.

## Setup

Read `config.json` beside this file. It names the model for each subagent role:

```json
{ "models": { "code-review": "<model>", "steward": "<model>" } }
```

When the file or a role is missing, list the models you can start subagents with, ask the user which one each role
should use, and save the answers there. Suggest a strong model for `code-review`, from a different family than the
one writing the code, and a fast one for `steward`.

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

## Review loop

1. **Review:** run the `code-review` skill in a fresh subagent on the `code-review` model; never review your own
   work.
2. **Act:** when the review leaves inline findings, a check fails or the PR conflicts, run the `steward` skill in a
   subagent on the `steward` model. A push goes back to step 1, which reviews only the new diff. Replies without a
   push go back to `code-review`, which only checks its threads against them.
3. **Wait** for the next event instead of polling, with `gh event listen --resource <pr-url>` on review, check suite
   and merge-conflict events, and handle it as in step 2.

Stop when one of these happens, then report what the PR still needs with the `approvals` skill:

- the head commit is reviewed, its required checks are green and every review thread is resolved;
- a finding stays open after `code-review` checked the reply to it; the maintainer settles it;
- `steward` escalated, or review and fixes went three rounds without converging;
- the PR was merged or closed, or the user stops you.

When asked only to open the PR, stop after the first review.

## Summary

One line: the PR URL, its head commit, the review rounds, and what it waits on.
