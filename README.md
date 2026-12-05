# Top Dungeon Farmer Defense

![Status: under development](https://img.shields.io/badge/status-under%20development-orange)

A cozy, colorful low-poly 3D tower defense with farming, built with [Bevy](https://bevy.org). Plant crops
along the ants' paths, let your rabbit farmers harvest them, sell crops to the peddler, and place animal
defenders to protect the warp crystal.

## Current prototype

One four-minute level is playable with tomatoes, ants and Knight Bunnies. An ant's color shows its strength:
green, then blue, red and purple. Balance and visuals are still experimental.
The level is won once its timeline has run out and every enemy is gone; it is lost if the warp crystal breaks.
The timeline bar at the top right shows the whole level: the current time, each wave and the final sell window.

- Pick a difficulty from the menu, and return to it from the results screen.
- The farmer walks where you point, plants in free soil-bed cells, harvests ripe crops, eats tomatoes and casts
  Growth Boost. A gold preview shows where a crop will go; red means planting is blocked. Rabbits harvest on their
  own.
- Shift + right-click a crop, ripe or not, to remove it and free its cells; it gives no harvest and no seed back.
- Hire Knight Bunnies to defend the farm.
- Send the peddler away with a cargo of goods to sell: left-click him (he glows under the cursor) or press `S`
  to pack his cargo. Farming continues while he travels: he fades, the panel shows when he returns, and his
  gold arrives then. Hiring is unavailable until he is back.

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

## Documentation

- [`AGENTS.md`](AGENTS.md), [`REVIEW.md`](REVIEW.md), [`.claude/approvals.yml`](.claude/approvals.yml) and
  [`.agents/skills/`](.agents/skills/): instructions for coding agents.
- [Game design document](docs/GDD.md): current game direction.
- [Farm art references](art/references/): level visual target, scale lineup and character turnarounds.
- [Feature designs](docs/superpowers/specs/): what each change set out to do. `docs/adr/`: architecture decisions.
