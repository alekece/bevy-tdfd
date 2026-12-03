# Top Dungeon Farmer Defense

![Status: under development](https://img.shields.io/badge/status-under%20development-orange)

A cozy, colorful low-poly 3D tower defense with farming, built with [Bevy](https://bevy.org). Plant crops
along the ants' paths, let your rabbit farmers harvest them, sell crops to the peddler, and place animal
defenders to protect the warp crystal.

## Current prototype

One four-minute level is playable with tomatoes, green ants and Knight Bunnies. The farmer can plant, harvest,
sell, eat tomatoes and cast Growth Boost. Balance and visuals are still experimental.

To sell, press `S` to pack the peddler's cargo: up/down selects goods, left/right sets the quantity,
Enter sends, and Esc cancels. Farming continues. Gold arrives on return; hiring is unavailable while he is away.

- Menu: choose a difficulty with the buttons or `1`, `2` and `3`.
- Right-click a free cell in a soil bed to plant, a ripe crop to harvest, or open ground to walk.
  The gold preview shows the snapped footprint; red means planting is blocked. The preview hides while you
  choose cargo. Rabbits harvest on their own.
- `G` casts Growth Boost, `E` eats, `S` sells, and `K` then left-click hires a Knight Bunny.
- Results: press `R` to return to the menu.

## Run

Linux needs ALSA, udev and Wayland headers. On Debian/Ubuntu, run:
`sudo apt install libasound2-dev libudev-dev libwayland-dev pkg-config`.
See Bevy's [Linux dependencies](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md)
for other distributions.

```sh
cargo run --features dev   # development: faster rebuilds, asset hot reloading
cargo run --release        # optimized build
```

### Local browser preview

With Docker and Compose installed, run `docker compose up --build` and open
[localhost:8080](http://localhost:8080). The first build compiles Bevy for WebAssembly and may take a while.
The preview uses the same game and assets as the desktop build. After editing either, stop with Ctrl+C and run
the same command again. Run `docker compose down` to remove the preview container and network.

## Checks

```sh
cargo +nightly fmt --all
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

On pull requests, `Required checks` reports whether all applicable CI checks passed. CI checks documentation diffs for
whitespace errors and conflict markers. Changes outside Markdown and `docs/` also require all three Rust checks.
A green check is not a review approval.

## Defender Area

Each Knight Bunny's Defender Area stays marked on the ground, even when the bunny leaves its post.
Hover the bunny to brighten its ring. While hiring, a broken terracotta ring marks a blocked spot.
The ward lies beneath crops and marks defended ground, not the reach of a melee attack.

## Working with agents

Agents turn issues into PRs following [`AGENTS.md`](AGENTS.md). Three loops look after them, each in its own
Copilot CLI session in this repository, and run while that session stays open:

- `/every 30m /review` reviews each open PR and posts verified findings as threads. Start it on a different model
  family from the one that writes the code, so it misses different things.
- `/every 30m /steward` fixes failing checks, conflicts and review feedback, asks you about design questions, and
  never approves or merges.
- `/every 1d /audit` reviews code already on `main`, opens bug, refactor and test issues, and posts a weekly summary
  of how PRs went.

## Documentation

- [`AGENTS.md`](AGENTS.md): how we work, the delivery workflow, and the Rust and Bevy conventions.
- [`REVIEW.md`](REVIEW.md): review rules and risk levels.
- [Agent skills](.github/skills/): how agents verify a change in the game, review and look after open PRs, and
  audit `main`.
- [Game design document](docs/GDD.md): current game direction.
- [Farm art references](art/references/): level visual target, scale lineup and character turnarounds.
- [Feature designs](docs/superpowers/specs/): what each change set out to do. `docs/adr/`: architecture decisions.
