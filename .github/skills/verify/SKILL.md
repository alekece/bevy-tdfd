---
name: verify
description: >-
  Run the game and exercise a change end to end, capturing a screenshot or clip as evidence. Use before opening or
  updating a PR that changes gameplay, visuals, controls or UI, or when asked to verify, try it in game, or capture
  evidence.
---

# Verify a change in the game

Show that the change does what its issue asks in the running game, and capture evidence a reader can trust. Report the
steps you ran and what you saw; never report success without them.

## Run the game

- **Browser preview** (default): from the worktree, run `docker compose -p <worktree-folder> up --build -d` and open
  <http://localhost:8080> in the browser tool. Stop it with `docker compose -p <worktree-folder> down` when done.
- **Desktop**, when the change depends on audio, hot reload or native input: `cargo run --features dev`.

## Exercise the change

Click the canvas, then use the controls in the [README](../../../README.md#current-prototype). Exercise the changed
behavior and the nearby behavior it could break. Check a visible change against the GDD's
[look and sound](../../../docs/GDD.md#look-and-sound) principles. For a character, keep its identity from its
[turnaround](../../../art/references/README.md#character-turnarounds): silhouette and colors. The farm visual target
is concept art, not a layout to match.

## Capture evidence

- Screenshot the canvas element: one screenshot for a static change; for motion or interaction, frames at a fixed
  interval named `frame-001.png`, `frame-002.png`, … and joined into a clip with
  `convert -delay 30 -loop 0 frame-*.png clip.gif`.
- Save evidence under `.playwright-mcp/`, which Git ignores, and attach it to the PR description. Caption it with
  what it shows and the commit it was taken from.

## Gotchas

- The first preview build compiles Bevy for WebAssembly and takes about ten minutes; later builds reuse the cache.
- If the build stalls after cargo finishes, the active Docker builder may be another project's container builder.
  Run the same command with `BUILDX_BUILDER=default`.
- The preview always uses port 8080, so only one runs at a time. Stop another worktree's preview first.
- The canvas is a fixed 1280×720. A viewport screenshot crops it or adds empty space; screenshot the canvas element.
- Keys do nothing until the canvas has focus.
- 404 errors for `favicon.ico` and `*.meta` files in the console are expected.
- The level clock runs in real time; the HUD shows when the next wave arrives.
- GitHub rejects image uploads made with App tokens. Upload evidence with the maintainer's own login, not through
  `alekece-worker`: save the current description with `gh pr view <n> --json body -q .body > body.md`, reference
  each file by its local path in it, then run `gh pr edit <n> --body-file body.md --attach <file>`. `--body-file`
  replaces the whole description. Everything else stays with the worker.
