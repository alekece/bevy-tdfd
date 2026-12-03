---
name: review
description: >-
  Review open pull requests as an agent that did not write them, verify each finding, and post the verified ones as
  tagged review threads. Use for "review open PRs", "review PR #n", or on an /every loop next to the steward.
---

# Review open pull requests

Make one pass over the open, ready pull requests, then stop with a short summary. Review; never edit code, push,
approve or merge. Skip drafts and Dependabot PRs.

## What is yours

Every review you post carries the marker `<!-- review-skill sha=<commit> -->` with the commit you reviewed. Your last
review is the latest one with that marker; other reviews, including bare replies, are not reviews of yours. Your
threads are those whose first comment starts with `Important:` or `Nit:`. End each of your replies with the marker
`<!-- review-skill reply -->`.

Skip a PR when your last review covers its head commit and every unresolved thread of yours ends with your own
comment, its first comment or a marked reply. When only threads changed, check those whose last comment is someone
else's, without posting a new review; only reviews count toward the round cap below.

## Each PR

Review in a detached worktree at `.worktrees/review-<pr>` on the PR's head commit, never in the PR's own worktree,
which the steward may be using. Follow the [review guide](../../../REVIEW.md) against the PR's issue. On a PR you
reviewed before, review only what the PR itself changed since that commit: compare `origin/main...<reviewed>` with
`origin/main...HEAD`, leaving out what merging `main` brought in.

Before posting, have a separate agent check each finding against the code. Keep it only if that agent confirms it;
drop findings that are only about style, naming or cleanup. Tag each kept finding:

- **Important:** a blocking finding: a concrete failure or an unmet requirement the PR introduces.
- **Nit:** a non-blocking improvement worth making now. Post at most three.
- **Pre-existing:** a real problem the PR did not introduce. It does not block this PR.

After three reviews of the same PR, post only Important findings; if one is still open, say in the review body that
the maintainer should step in.

## Post the review

Post one review with the `COMMENT` event, naming the commit you checked out. Put each Important and Nit finding as an
inline thread starting with its tag, on the line it concerns or, when that line is outside the PR's diff, on the
closest changed line it relates to. The ruleset blocks the merge until every thread is resolved. List Pre-existing
findings in the review body. Name the class of a bug, give the evidence and say what would resolve it. Never repeat a
finding already posted on the PR.

The review body starts with the count of findings by tag, then the marker. With nothing to report, post a body saying
so: it records that the commit was reviewed.

## Your earlier threads

Check each of your unresolved threads, even when no new commit was pushed:

- **fixed** by the new commits: resolve it;
- **answered** with a reason that holds: reply that you agree and resolve it;
- **otherwise:** reply with what is still missing and leave it open.

Leave other threads to the steward and the maintainer.

## Summary

One line per PR: the commit reviewed and the count of findings by tag.

## Gotchas

- Every reply to a thread also shows up as a review with an empty body; only the marker identifies your reviews.
- Inline comments can only sit on lines in the PR's diff.
- Resolving a thread needs the GraphQL `resolveReviewThread` mutation; the REST API cannot do it.
