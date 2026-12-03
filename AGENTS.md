# Creating a pull request

Start with the outcome in the GitHub issue. Deliver one change that leaves the game runnable. The creator's job ends
when the PR is open; it does not include watching CI, handling later feedback, approving or merging the PR.

## From issue to change

- Read the relevant code, callers and tests first. Use an isolated worktree under `.worktrees/` on a branch named
  `<type>/<issue>-slug`. Leave unrelated work alone.
- Decide how to implement the outcome. Ask the maintainer only when the answer would materially change that outcome.
  Routine work needs no separate design, plan or approval document. If an issue has an approved design, use it;
  after merge, its design and plan record history, not requirements for later changes.
- Keep secrets out of logs, commits and asset metadata. For project context, use the [game design](docs/GDD.md),
  [art references](art/references/README.md) and [asset credits](assets/CREDITS.md). Ask before changing game direction.
  Credit third-party or generated assets and check redistribution rights. Keep the [README](README.md) current when
  setup or player behavior changes.

## Rust and Bevy principles

- Put rules on the types that own the data. Use systems to coordinate entities and resources. Model invariants in
  types, validate external data at its boundary, and keep pure rules testable without running the engine.
- Compose behavior from the data it needs, not the identity of its caller. Improve shared behavior when a real need
  emerges; keep caller-specific exceptions out of it. Give plugins clear ownership and communicate through their
  public components, messages or other explicit interfaces.
- Make timing and ordering explicit where they affect the outcome. Gameplay should not depend on rendering frame rate.
  Control time and randomness in tests; use headless integration tests when the interaction between systems matters.
- Respect entity lifetimes and keep shared data layouts consistent across boundaries. Avoid recreating shared assets
  on hot paths. Document the contract callers rely on. Prefer a small change over a speculative abstraction.

### Rust conventions in this repository

- Use free functions only for Bevy systems, observers, run conditions and tests.
- Name variables for the values they hold. Group related statements; use blank lines around control flow, after
  `let` groups and before return expressions, except when the expression stands alone.
- Within a file: constants, types, traits, implementations, plugin, then systems. Keep each type's impls under it.

## Before opening the PR

1. Verify the outcome, not just compilation. For code changes, run the [Rust checks](README.md#checks).
   For gameplay changes also [run the game](README.md#run). For docs-only changes, check the affected instructions and
   links. Never weaken a test to get a pass.
2. Before marking a player-visible change ready, put evidence **in the PR description** with a caption explaining it.
   Use a screenshot for static appearance and a short clip for motion or interaction. Capture the build the change
   affects; the [browser preview](README.md#local-browser-preview) is one option, not a requirement.
3. Give a fresh reviewer the issue, diff, evidence and [review guide](REVIEW.md). Fix blockers, rerun affected checks
   and get the fixes re-reviewed. If an essential check, required screenshot or clip, or independent review is missing,
   open a **draft** and say what would make it ready. If a blocker remains after three rounds, stop, open a draft and
   ask the maintainer about that blocker.
4. Open the PR against `main` and link the issue. Describe the outcome, how to try it, the checks and their results.
   Explain consequential choices and alternatives briefly. For a new plugin, explain what it owns and how it connects;
   link a reference that explains the design. In **Review and risk**, give the risk level and reason, verdict, blockers
   fixed and any remaining findings. If not independently reviewed, say so and rate it at least medium risk.
   Then stop.

After local work finishes and no build or test is running, run `cargo clean` in this task's worktree only.
