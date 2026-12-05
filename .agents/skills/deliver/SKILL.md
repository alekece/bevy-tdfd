---
name: deliver
description: >-
  Take a GitHub issue all the way to a reviewed pull request: triage, implement, verify, simplify, security review,
  then ship, which loops code review and steward and ends with approvals. Use for "deliver #n", "take #n to a PR"
  or "work on #n end to end".
---

# Deliver an issue

Run these steps in order on one issue, passing each result to the next. Stop when a step stops.

1. **`triage`:** continue only when the issue is Ready. A ready issue needs no separate design, plan or approval.
2. **`implement`:** make the change.
3. **`verify`:** prove the issue's verification scenario with the project's skill. Without one, run the checks the
   agent instructions (`AGENTS.md` or `CLAUDE.md`) list: format, lint and the targeted tests, and the full suite
   when the change touches shared code or configuration. Leave the rest to CI.
4. **`simplify`:** clean the diff, then rerun the checks it touched.
5. **Security review:** review the diff, for example with `/security-review`, and fix what you find.
6. **`ship`:** pass it the evidence from step 3. It opens the PR, loops `code-review` and `steward`, and ends with
   `approvals`.

Note each command or step and its result; never weaken a test or report a check you didn't run. Once no build or test
is running, do the cleanup the agent instructions ask for.
