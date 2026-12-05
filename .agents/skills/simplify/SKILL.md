---
name: simplify
description: >-
  Simplify a change before it is pushed: remove what its goal doesn't need and make what remains easier to read,
  without changing behavior. Works on the diff only. Use for "simplify", "clean up the diff", or before opening or
  updating a PR.
---

# Simplify a diff

Read the diff against its base and the goal it serves, such as the linked issue. Edit only what the diff changed;
note other problems instead of fixing them.

Look for:

- code, files, configuration or docs the goal doesn't need: debugging leftovers, unused helpers, speculative
  options, commented-out code;
- new code that duplicates something the codebase already has; use what exists;
- an abstraction with a single use, or a layer that only forwards calls;
- tests that restate the implementation instead of checking behavior, or repeat another test;
- comments that repeat the code.

Keep the behavior, public interfaces and useful tests, and follow the conventions in the agent instructions
(`AGENTS.md` or `CLAUDE.md`). Then rerun the checks that cover what you changed.

Report what you removed or changed in a few lines, or say plainly that there was nothing to simplify.
