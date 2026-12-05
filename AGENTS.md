# Top Dungeon Farmer Defense

A cozy, low-poly 3D tower defense with farming, written in Rust with [Bevy](https://bevy.org) as a single crate.
Game direction lives in the [game design](docs/GDD.md), visual identity in the
[art references](art/references/README.md), and asset licenses in the [credits](assets/CREDITS.md).

Make the smallest change that fully solves the problem without sacrificing readability or useful tests. Follow
existing abstractions; don't introduce speculative ones. A clear issue needs no separate brainstorming, design or
plan approval: ask only when a missing decision would change the outcome.

## Commands

- Run: `cargo run --features dev`, or `docker compose up --build` for the
  [browser preview](README.md#local-browser-preview).
- Format: `cargo +nightly fmt --all` (nightly is required for import grouping).
- Lint: `cargo clippy --all-targets --locked -- -D warnings`
- Test: `cargo test --locked <filter>`, where the filter is the affected module or test; drop it for shared code.

CI's `Required checks` runs all three on changes outside Markdown and `docs/`, and a whitespace check on docs.

## Rust and Bevy principles

- Put rules on the types that own the data. Use systems to coordinate entities and resources. Model invariants in
  types, validate external data at its boundary, and keep pure rules testable without running the engine.
- Compose behavior from the data it needs, not the identity of its caller. Give plugins clear ownership and
  communicate through their public components, messages or other explicit interfaces.
- Make timing and ordering explicit where they affect the outcome. Gameplay must not depend on frame rate. Control
  time and randomness in tests; use headless integration tests when the interaction between systems matters.
- Respect entity lifetimes and keep shared data layouts consistent. Avoid recreating shared assets on hot paths.
  Document the contract callers rely on.

### Rust conventions in this repository

- Use free functions only for Bevy systems, observers, run conditions and tests.
- Name variables for the values they hold. Group related statements; use blank lines around control flow, after
  `let` groups and before return expressions, except when the expression stands alone.
- Within a file: constants, types, traits, implementations, plugin, then systems. Keep each type's impls under it.

## Game, UI and assets

- Ask before changing game direction. Keep the [README](README.md) current when setup or controls change.
- The game is mouse-driven with keyboard shortcuts. Keep the HUD and ground cues readable and check visible
  changes against the GDD's [look and sound](docs/GDD.md#look-and-sound). Keep each character's silhouette and colors.
- Credit third-party or generated assets and check redistribution rights. Keep secrets out of logs, commits and
  asset metadata.

## Pull requests

- Work in a worktree under `.worktrees/` on `<type>/<issue>-<slug>`, where the type is one of the
  [PR templates](.github/PULL_REQUEST_TEMPLATE/): `feature`, `fix`, `docs` or `chore`.
- The maintainer squash-merges. Merging `main` dismisses an approval, so merge it only to resolve a conflict.
- The Rust CI jobs take several minutes; wait for `Required checks` instead of pushing again.
- On a Dependabot PR, comment `@dependabot rebase` for a conflict and leave anything else to the maintainer.
- Once no build or test is running, run `cargo clean` in your own worktree only.
- Propose a new rule here or in [REVIEW.md](REVIEW.md) only when the same feedback repeats on two PRs and can be
  spotted from a diff; the maintainer approves it. Remove rules that no longer catch anything.
