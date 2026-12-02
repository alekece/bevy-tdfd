# Defender Area

The player should be able to spot a gap between defenders without having to point at each bunny.
This revises the hover-only presentation in [#19](https://github.com/alekece/bevy-tdfd/issues/19).

- Keep a quiet ivory rim at every defender's post, at its actual guard radius. A moving bunny does not drag its ward.
- Give the rim one small crest. Briefly pulse outward on placement, then leave the center clear.
- Hovering a defender emphasizes its rim. While hiring, distinguish blocked spots by a broken terracotta line.
  Keep the other posts visible so the player can judge a gap.
- Draw the ward above the ground but below crops and actors. A tomato crossing the rim hides it: neither the crop nor
  the bunny takes on the ward's color. No changes to placement, attack reach, or crop rules.

Prefer a clear center over a permanent tint: occupied territory should not suggest that plants there have a bonus.
Use one visual style now, not a configurable catalogue of symbols for future defenders.
