---
name: review
description: >-
  Review open pull requests as an agent that did not write them, verify each finding, and post the verified ones as
  tagged review threads. Use for "review open PRs", "review PR #n", or on an /every loop next to the steward.
---

# Review open pull requests

Make one pass over the open, ready pull requests, then stop with a short summary. Review; never edit code, push,
approve or merge. Skip drafts, Dependabot PRs and PRs whose head commit you already reviewed: your last review on the
PR names the commit it covered.

## Each PR

Review the PR against its issue following the [review guide](../../../REVIEW.md), in a worktree under `.worktrees/`
on the PR's head commit. On a PR you reviewed before, review only the diff since that commit.

Before posting, have a separate agent check each finding against the code. Keep it only if that agent confirms it;
drop findings that are only about style, naming or cleanup. Tag each kept finding:

- **Important:** a concrete failure or an unmet requirement the PR introduces.
- **Nit:** a minor improvement worth making now. Post at most three.
- **Pre-existing:** a real problem the PR did not introduce. It does not block this PR.

## Post the review

Post one review with the `COMMENT` event. Put each Important and Nit finding as an inline thread starting with its
tag, on the line it concerns or, when that line is unchanged, on the closest changed line it relates to. Open threads
block the merge until they are answered. List Pre-existing findings in the review body instead. Name the class of a
bug, give the evidence and say what would resolve it. Never repeat a finding already posted on the PR.

The review body starts with the count of findings by tag, then names the reviewed commit. With nothing to report,
post a body saying so: it records that the commit was reviewed.

## Earlier threads

On a re-review, look at each of your unresolved threads:

- **fixed** by the new commits: resolve it;
- **answered** with a reason that holds: reply that you agree and resolve it;
- **otherwise:** reply with what is still missing and leave it open.

Leave threads opened by anyone else to the steward and the maintainer.

## Summary

One line per PR: the commit reviewed and the count of findings by tag.

## Gotchas

- Inline comments can only sit on lines in the PR's diff.
- Resolving a thread needs the GraphQL `resolveReviewThread` mutation; the REST API cannot do it.
