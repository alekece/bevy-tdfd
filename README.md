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

## Checks

```sh
cargo +nightly fmt --all
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

## Documentation

- [`AGENTS.md`](AGENTS.md): how we work, the delivery workflow, and the Rust and Bevy conventions.
- [`REVIEW.md`](REVIEW.md): review rules and risk levels.
- `docs/designs/`: approved designs. `docs/adr/`: architecture decisions.
