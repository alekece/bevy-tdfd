---
name: verify
description: >-
  Prove a change does what its issue asks with the cheapest convincing evidence: a headless test for game rules,
  the running game only for what a player sees or does. Use before opening or updating a PR, or when asked to
  verify, try it in game, or capture evidence.
---

# Verify a change

The issue's verification scenario and expected result define done. Use the first level below that proves them, then
report the steps you ran and what you saw; never report success without them.

## 1. Game rules: a headless test

For rules, timing, waves, economy, agent behavior or level flow, write the scenario as a test and run
`cargo test --locked <test-name>`. Build it on `TestApp` in [`src/testing.rs`](../../../src/testing.rs):
`App::level()` for the game flow, `App::headless()` for mechanics alone, and `advance_by` to move simulated time.
Reuse module helpers such as `FarmApp` or `RecipeApp`. The passing test is the evidence; don't run the game too.

## 2. What the player sees or does: the running game

Only for visuals, HUD, controls or feel. Exercise the scenario and the nearby behavior it could break, nothing more.

- **Desktop** (default, when a display is available): `cargo run --features dev`. Needed anyway for audio, hot
  reload or native input.
- **Browser preview**, only when no display is available: start
  `docker compose -p <worktree-folder> up --build -d` in the background as soon as the change compiles, and keep
  working while it builds. Open <http://localhost:8080> in the browser tool, then stop it with
  `docker compose -p <worktree-folder> down`.

Click the canvas, then use the controls below. Check a visible change against the GDD's
[look and sound](../../../docs/GDD.md#look-and-sound) and a character against its
[turnaround](../../../art/references/README.md#character-turnarounds): silhouette and colors.

## Controls

- Menu: `1`, `2` or `3` picks a difficulty. Results: `R` returns to the menu.
- Right-click a free soil cell to plant, a ripe crop to harvest, or open ground to walk.
- `G` casts Growth Boost, `E` eats, and `K` then left-click hires a Knight Bunny.
- Left-click the peddler or press `S` to sell: up/down picks goods, left/right sets the quantity, Enter sends and
  Esc cancels.

## Evidence

- One screenshot of the game window for a static change (the canvas element, when using the browser preview). A
  clip only when motion or interaction is the point: five to ten frames at a fixed interval named `frame-001.png`,
  … joined with `convert -delay 30 -loop 0 frame-*.png clip.gif`.
- Save evidence under `.playwright-mcp/`, which Git ignores regardless of which preview captured it. Caption it in
  the PR with what it shows and the commit.

## Keep it cheap

- Go straight to the scenario; don't play through the level. A state that takes minutes of play to reach belongs
  in a headless test.
- Stop once you have seen the expected result. Retry a flaky step once, then report what happened.
- If the game can't run for a reason outside the change, say so in the PR and rely on the headless evidence.

## Gotchas

- The first preview build compiles Bevy for WebAssembly and takes about ten minutes; later builds reuse the cache.
- If the build stalls after cargo finishes, the active Docker builder may be another project's container builder.
  Run the same command with `BUILDX_BUILDER=default`.
- The preview always uses port 8080. If another worktree's preview holds it, don't stop it: use the desktop build
  or say the preview was unavailable.
- The canvas is a fixed 1280×720. Screenshot the canvas element, not the viewport.
- Keys do nothing until the canvas has focus. 404 errors for `favicon.ico` and `*.meta` files are expected.
- Uploading images to a PR needs the maintainer's own GitHub login; app tokens are rejected.
