# Project conventions

Use [WORKFLOW.md](WORKFLOW.md) for issue-to-PR delivery. Make the smallest change that fully solves the problem
without sacrificing readability or useful tests. Follow existing abstractions; don't introduce speculative ones.

- Use the [game design](docs/GDD.md), [art references](art/references/README.md) and [credits](assets/CREDITS.md).
  Ask before changing game direction. Check redistribution rights and credit third-party or generated assets.
- Keep secrets out of logs, commits and asset metadata. Update the [README](README.md) when setup or player
  behavior changes. For UI, preserve readable HUD and ground cues and the documented mouse and keyboard controls.

## Rust and Bevy principles

- Put rules on the types that own the data. Use systems to coordinate entities and resources. Model invariants in
  types, validate external data at its boundary, and keep pure rules testable without running the engine.
- Compose behavior from the data it needs, not the identity of its caller. Improve shared behavior when a real need
  emerges; keep caller-specific exceptions out of it. Give plugins clear ownership and communicate through their
  public components, messages or other explicit interfaces.
- Make timing and ordering explicit where they affect the outcome. Gameplay should not depend on rendering frame rate.
  Control time and randomness in tests; use headless integration tests when the interaction between systems matters.
- Respect entity lifetimes and keep shared data layouts consistent across boundaries. Avoid recreating shared assets
  on hot paths. Document the contract callers rely on.

### Rust conventions in this repository

- Use free functions only for Bevy systems, observers, run conditions and tests.
- Name variables for the values they hold. Group related statements; use blank lines around control flow, after
  `let` groups and before return expressions, except when the expression stands alone.
- Within a file: constants, types, traits, implementations, plugin, then systems. Keep each type's impls under it.

## Commands

- `cargo run --features dev`, or `docker compose up --build` for the
  [local browser preview](README.md#local-browser-preview).
- `cargo +nightly fmt --all --check`
- `cargo clippy -p bevy-tdfd --all-targets --locked -- -D warnings`
- `cargo test -p bevy-tdfd --locked <test-filter>` (use an affected module or test name).
- See [README](README.md#checks) for the full CI commands and [game verification](.github/skills/verify/SKILL.md)
  for capturing evidence.
