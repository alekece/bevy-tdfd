# Local browser preview

Issue: [#23](https://github.com/alekece/bevy-tdfd/issues/23)

Run the real game locally in a browser so the implementer can check what a player sees and does.
The maintainer judges game feel, not whether the screen rendered or a click reached the game.

## Approaches

- **Docker Compose and Caddy (chosen):** one command builds the WebAssembly game and serves its static files.
  The first build costs time, but contributors do not have to install a matching web toolchain on the host.
- **Host build and local static server:** fewer container files, but each machine must set up the web tools.

## Running the preview

From the checkout being reviewed, `docker compose up --build` serves the game at `http://localhost:8080`.
Publish the port only on loopback. A build stage compiles the existing Bevy app; Caddy serves the resulting
page, WebAssembly, and game assets directly. There is no backend to proxy. Keep native development unchanged.
Document how to start, rebuild after a change, and stop the preview in the README.

## What counts as working

The implementer runs this check with Playwright, using player input rather than changing internal game state:

1. Open a fresh page and click a difficulty. Wait for the playable scene, not merely a canvas element.
2. Right-click a visible destination. Compare frames before and after to confirm the farmer moved toward it.
3. Press `S` and observe the cargo panel. Press `Esc` and confirm play is visible again.
4. Inspect the transition and a short sequence during play for blank frames, blinking UI, or obvious flicker.
   Check for runtime and asset-load errors. Attach screenshots or a short clip to the PR and state any limits:
   sampled frames can reveal flicker, but cannot prove it never occurs.

Keep headless Rust tests for game rules. A fresh code reviewer checks the implementation against this design
and repository guidance; the visual evidence answers the separate question of what actually appeared on screen.
Public hosting, a reference image for artistic direction, and changes to the development workflow are later work.
