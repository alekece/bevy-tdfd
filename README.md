# Top Dungeon Farmer Defense

![Status: under development](https://img.shields.io/badge/status-under%20development-orange)

A cozy, colorful low-poly 3D tower defense with farming, built with [Bevy](https://bevy.org). Plant crops
along the ants' paths, let your rabbit farmers harvest them, sell crops to the peddler, and place animal
defenders to protect the warp crystal.

## Current prototype

One four-minute level is playable with tomatoes, ants and Knight Bunnies. An ant's color shows its strength:
green, then blue, red and purple. The farmer can plant, harvest, sell, eat tomatoes and cast Growth Boost.
Balance and visuals are still experimental.
The level is won once its timeline has run out and every enemy is gone; it is lost if the warp crystal breaks.

To sell, left-click the peddler (he glows under the cursor) or press `S` to pack his cargo: up/down selects
goods, left/right sets the quantity, Enter sends, and Esc cancels. Farming continues. While he is away he
fades and the panel shows when he returns; gold arrives then, and hiring is unavailable until he is back.

- Menu: choose a difficulty with the buttons or `1`, `2` and `3`.
- Right-click a free cell in a soil bed to plant, a ripe crop to harvest, or open ground to walk.
  The gold preview shows the snapped footprint; red means planting is blocked. The preview hides while you
  choose cargo. Rabbits harvest on their own.
- `G` casts Growth Boost, `E` eats, `S` or left-clicking the peddler sells, and `K` then left-click hires a
  Knight Bunny; while hiring, a left click always places the bunny.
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

Agents follow [`AGENTS.md`](AGENTS.md) and the skills in [`.agents/skills/`](.agents/skills/), which Copilot and
Codex read. Each stage is started by hand; nothing runs on a schedule.

`solve` takes one issue to a proven change and hands it to `ship`: `triage` → change with a test that proves it →
`verify` → `simplify` → security review → `ship`, which loops `code-review` and `steward` and ends with
`approvals`. In Copilot CLI run `/autopilot Solve issue #77 with the solve skill`; in Codex `$solve 77`. Given a
task instead of an issue, `solve` first writes and opens the issue, asking you any decision it leaves open.

- **`triage`** checks an issue is ready, or asks the one decision that blocks it.
- **`verify`** proves the issue's scenario: a headless test for game rules, the running game for what players see.
- **`simplify`** removes what the diff doesn't need.
- **`ship`** opens the PR and loops: `code-review` reviews it in a fresh session against [`REVIEW.md`](REVIEW.md),
  `steward` fixes what comes back, and each push gets a review of the new diff only. It waits for GitHub events
  instead of polling, stops on escalation or after three rounds, and finally asks `approvals` what the latest commit
  still needs under [`.claude/approvals.yml`](.claude/approvals.yml). You approve and squash-merge.

Every skill also runs on its own, such as `triage` over the open issues or `steward` on one PR event. To wait for
the next event yourself, run:

```sh
gh event listen --resource <pr-url> \
  --event com.github.pull_request.review.submitted.v1 \
  --event com.github.pull_request.check_suite.status.changed.v1 \
  --event com.github.pull_request.merge_conflict.v1
```

Every skill except `verify` and `audit` holds nothing specific to this project, so they can move to your personal
skills; project details live in `AGENTS.md`, `REVIEW.md` and the approval policy. Claude Code has its own
`/ship`, `/simplify`, `/code-review` and `/steward`, so `.claude/skills/` links only the others. The `audit`
skill reviews code already on `main`.

## Documentation

- [`AGENTS.md`](AGENTS.md): project conventions and commands.
- [`REVIEW.md`](REVIEW.md): what reviewers flag.
- [`.claude/approvals.yml`](.claude/approvals.yml): which changes need a person's approval.
- [Agent skills](.agents/skills/): how agents triage and solve issues, verify in game, ship, review, look after
  PRs and audit.
- [Game design document](docs/GDD.md): current game direction.
- [Farm art references](art/references/): level visual target, scale lineup and character turnarounds.
- [Feature designs](docs/superpowers/specs/): what each change set out to do. `docs/adr/`: architecture decisions.
