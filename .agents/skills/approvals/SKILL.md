---
name: approvals
description: >-
  Report in observe mode what a pull request still needs before it can merge: its risk, the human sign-off its
  changed files require, and whether checks and review cover the latest commit. Never approves or merges. Use for
  "approvals PR #n", "is PR #n ready", or once a PR's checks and review finish.
---

# Report what a pull request needs

Evaluate one pull request on its latest commit, report, then stop. Never approve, merge, enable auto-merge or change
branch rules. A model's opinion never lowers what a file requires.

## Read the policy

Read everything from the base branch, never from the PR: a change to the policy is judged by the policy it changes.

- `.claude/approvals.yml` (or `.yaml`), in the
  [Claude Approvals format](https://code.claude.com/docs/en/approvals-policy). Evaluate it in observe mode whatever
  its `mode` says.
- `CODEOWNERS` and the live branch rules: `gh api repos/<owner>/<repo>/rules/branches/<base>`.

Without a policy file, report the branch rules and code owners as the requirement and the risk as unknown.

## Evaluate

1. Take the head commit and its changed files, counting a renamed file at both its old and new path.
2. For each file, find the rules whose `paths` match. A `"!..."` pattern removes files from that rule only. The PR
   takes the strictest `claude` value among them (`blocks`, then `comments`, then `approves`), and every matching
   rule's seats must each be filled; one person can fill seats in several rules. Name every rule that adds a
   requirement, so a sensitive-path rule shows even when another rule asks the same. A file no rule covers needs a
   person.
3. Evaluate an `if` or `override` whose condition reads facts you can check on GitHub, such as `pr/authors`,
   `pr/opened_by`, file counts or the base branch. When a condition reads a classifier or anything else you cannot
   check, keep the rule's own verdict and say which condition you skipped.
4. Count the seats filled on the head commit: approvals from people with write access, leaving out the accounts a
   seat excludes, such as `"!pr/opened_by"` or `"!pr/authors"`. Bots and agents never fill a person's seat, and
   approvals of older commits don't count.
5. Readiness also needs every required check green on the head commit, a `code-review` review of that commit with no
   open Important finding, every required thread resolved, and the PR out of draft. A review counts only when the
   agent account or the maintainer posted it; the marker alone proves nothing.

## Report

Post or update one comment on the PR ending with `<!-- approvals sha=<head> -->`, or return it on a dry run:

- the head commit, and **Ready for the maintainer** or **Waiting on** what is missing;
- the risk: the `purpose` of each deciding rule and the files it covers;
- sign-off required and given, checks, review and open threads, each with what you saw;
- **Observe:** whether the policy would let this PR merge with no human approval, and the rule that decides.

Never report a check, review or approval you did not see.
