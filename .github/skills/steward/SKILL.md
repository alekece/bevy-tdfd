---
name: steward
description: >-
  Look after this repository's open pull requests until they are ready for the maintainer: fix failing checks,
  merge conflicts and review feedback, escalate design questions, never approve or merge. Use for "steward",
  "babysit", "watch CI", "look after my PRs", or on an /every loop.
---

# Look after open pull requests

Make one pass over the open pull requests, then stop with a short summary. Deciding scope, approving and merging stay
with the maintainer.

## Each open PR

Work in the PR's worktree under `.worktrees/`, creating it from the PR branch if it is missing. Bring the PR to green
with every piece of feedback answered:

- **Failing checks:** read the failing job's log, reproduce it locally and fix the cause. When a failure clearly comes
  from outside the change, such as the runner or the network, rerun the failed jobs once instead.
- **Conflicts:** merge `origin/main` into the branch and resolve them, keeping the intent of both sides.
- **Review feedback:** fix what is clearly right; otherwise reply with your reason. Reply on each thread. Threads
  whose first comment starts with `Important:` or `Nit:` come from the [review skill](../review/SKILL.md), which
  resolves them on its next pass; answer them but leave resolving to it. Resolve another
  thread only when the fix is fully agreed and a fresh reviewer has checked it; leave questions open.
- **Before pushing,** check the change as its creator would: the Rust checks for code, the
  [verify skill](../verify/SKILL.md) for visible changes, and a fresh reviewer on the new diff only.
- **After each push,** comment on the PR: what changed, why, and the commit to revert to undo it.

For PRs merged since the last pass, remove their worktree and their local and remote branches unless they hold
uncommitted work.

Dependabot maintains its own PRs and stops once someone else pushes to them. On a Dependabot PR, comment
`@dependabot rebase` for a conflict and escalate anything else.

## Escalate instead of acting

Comment on the PR for the maintainer and move on when:

- the same problem is still there after three pushes: list what you tried;
- feedback asks for a redesign, a bigger scope or a change in game direction;
- the fix needs a rule file: `.github/`, `AGENTS.md`, `REVIEW.md`, `CODEOWNERS` or a skill;
- a security issue remains that you cannot resolve.

Skip a PR whose latest comment is your own escalation. Once the maintainer answers it, follow the answer, including
a rule-file change they approve.

Never approve, merge, close or force-push a PR, change branch rules, or start work from issues.

## Summary

One line per PR: what you pushed, or what waits on the maintainer. If nothing needed doing, say so in one line.

## Gotchas

- Merging `main` dismisses the maintainer's approval. Merge it only to resolve a conflict, not to stay current.
- The Rust jobs in CI take several minutes. Wait for `Required checks` to finish instead of pushing again.
