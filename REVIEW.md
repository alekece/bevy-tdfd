# Review instructions

Reviewers read this file from the base branch, never from the pull request under review.

## What Important means here

- Gameplay that breaks a rule in the [GDD](docs/GDD.md), depends on frame rate, or leaves the level unwinnable.
- A panic, lost or corrupted data, or level data accepted without validation.
- An unmet acceptance criterion from the issue, or evidence that doesn't show the requested behavior.
- For docs and agent instructions: they lie or contradict another rule. For CI and config: a check is skipped,
  weakened or misrouted.

Style and naming are Nit at most.

## Always check

- A bug fix addresses the root cause and has a regression test when the bug is reproducible.
- The [engineering principles](AGENTS.md#rust-and-bevy-principles): rules on the owning type, explicit timing and
  ordering, entity lifetimes.
- A player-visible change keeps the README's controls accurate and comes with a screenshot or clip.
- New third-party or generated assets are credited in `assets/CREDITS.md`.

## Keep it quiet

- Report at most three Nits. Skip `Cargo.lock` and binary art files.
- Don't report what CI already enforces: formatting, clippy warnings and failing tests.
- Behavior claims need a file and line, and say whether they are confirmed or a hypothesis.
- Tag problems the PR didn't introduce as Pre-existing; they don't block it.
- Name the class of a bug so the author fixes every instance. Never repeat a finding already posted.
- Start the summary with the count of findings by tag, and say plainly when there is nothing to fix.
