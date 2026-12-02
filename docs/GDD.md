# Top Dungeon Farmer Defense: game design

Status: revision approved 2026-11-30, building on the design approved on 2026-11-27. The next three playable
steps are listed under [Prototype](#prototype); later ideas are not requirements for those steps.

The approved design is tracked in [#10](https://github.com/alekece/bevy-tdfd/issues/10). The first
playable prototype is tracked in [#11](https://github.com/alekece/bevy-tdfd/issues/11).

This document describes the game: what the player sees, does and decides. How it is built (plugins, data
formats, libraries) belongs in the technical designs and ADRs.

## Pitch

A cozy, low-poly 3D tower defense with farming. A weak farmer grows magical crops on top of a tower.
Rabbits harvest them, the peddler cat sells them, and the gold recruits animal defenders. Waves of
monsters, getting stronger by the minute, march along the paths to eat the crops and break the warp crystal.

Inspired by the webtoon *The Top Dungeon Farmer* (*Solo Farming in the Tower*). It is an homage, not an
adaptation: names and designs are original, and webtoon names (Sejun, Cuengi) are not used.

## Design intent

Make a cozy tower defense where farming is an active part of the defense economy, not just decoration.
The farmer's time creates meaningful tradeoffs between growing the farm, preparing defenders and
responding to threats.

## Approaches considered

- **Classic tower defense with passive crop income:** rejected because farming would not be a meaningful
  player activity.
- **Full farming simulation:** rejected to keep the game focused on defending the tower.
- **Chosen: cozy tower defense with simple farming actions.** Planting, harvesting and petting take the
  farmer's time, while crops fund the defense. This keeps farming active without making it a full farming
  sim.

## Pillars

- **Cozy, even in a fight.** Relaxed mood, chunky expressive creatures and food. Monsters are pests, not
  horrors.
- **Farm to defend.** Every defense is paid for by the farm, and the farm is what the enemies want.
- **Placement is the skill.** Where you put plants and defenders matters more than reflexes.
- **Never make the player wait.** Timers are short and there is always something to do.

## Core loop

The farmer plants seeds; the farmer and helper rabbits pick the harvest. Keep a tomato to eat, use it for
seed, or put it in the peddler's shipment. The cat sells the cargo downstairs and pays the farmer on
return. Gold buys defenders and care for them. Later, cooking and offerings give produce other uses.

## A level

### Map

- Viewed from above at an angle; the player clicks to select and place.
- Spawners connect to the **warp crystal** through one or more paths. Give the crystal a tall, luminous silhouette
  so the player can pick out the destination at gameplay distance. One path is easy to defend; with several,
  enemies choose a route.
- **Walls are level terrain**, not purchases. They shape the paths. The map is mostly planting beds and
  paths.
- A **planting bed** is a level-authored patch of soil with rows of planting spots, not a single plant.
  The lane can run alongside a bed or between two beds. The designer places the soil; the player places
  their crops. The planting grid doesn't restrict where enemies can walk.
- **Defenders** can be placed freely, not just on marked pads. Leave room between beds and bends for several
  substantial Defender Areas. A post should guard a stretch of lane, not just the ground beneath the animal.
- **Shared coverage (design target):** each defender has its own tolerance for sharing its area. A solitary
  defender can allow no overlap; two defenders that are incompatible cannot share ground even if they have
  budget left. A placement must respect the newcomer and every affected neighbor.
  For example, a defender that allows 30% total overlap and already shares 25% of its area has five percentage
  points left, not another 30% for each neighbor. Compatible defenders can cover a choke point together.
  The percentages are balance choices, not a universal rule. The current prototype still rejects all overlap.
  Placement shows the verdict. Plants can grow inside any Defender Area.

### Start

- The player picks easy, normal or hard. Difficulty sets the starting seeds and gold.
- Every level starts with the farmer and the rabbit couple: two farmer rabbits. No crops or defenders are
  placed yet.

### Win, loss and score

- The crystal breaking is the only defeat. Having no gold, seeds, crops or defenders is not game over;
  the player can keep playing or choose to retry or quit.
- In a campaign level, victory comes when the final wave has finished spawning, no enemies remain
  (including those raiding a bed), and the crystal is standing. The clock forecasts attacks, not victory.
- A results screen shows a score. Levels can be replayed to beat it, and some are designed around a
  particular strategy.

### Waves

Each level has a wave script: which enemies, their color tier, their timing, and any Blue Moon nights.

- The first attack is timed by the level, not by a universal midpoint. Give the player time to do
  something useful: a small level might send enemies in the first minute; another might give one or two
  minutes to prepare. The script can send groups or a steady trickle, with a final attack in campaign play.
- Aim for roughly five minutes or more in a normal level. Longer, harder levels can reach ten to fifteen
  minutes by adding waves and decisions, not by making the farmer wait longer for tomatoes.
- A **timeline bar** shows the whole level: where the player is now, the coming waves and the Blue Moons.
  The player always sees a Blue Moon coming.
- Idea to explore: a day and night cycle on the timeline, where some nights are Blue Moons.

## Enemies

### Ants

- A soldier-ant head carries two hooked mandibles below the antennae. At gameplay distance, the open jaws and low,
  forward stance distinguish a raider from the friendly farm insects without relying on its tier color.
- Come from spawners, in growing numbers over time.
- **Color is strength**, rising over time: green → blue → red → purple.
- They always stop to attack; they never deal damage while walking past.
- **Behavior is separate from color:**
  - **Eater:** when the ant passes close to a planted bed, it can leave the lane and eat the crops in
    that bed one at a time, even if only the back row is planted. When the bed is empty it rejoins the
    path. It can then discover a different bed; it does not raid both sides of the lane at once.
  - **Biter:** stops, bites, then continues toward the crystal.
- After the plants, they attack the crystal.

### Locusts

- Hooked chewing jaws, folded jumping legs and swept-back wings give the locust a sharper silhouette than the bee.
  Model the wings with a few broad planes rather than detailed veins.
- A flying family that ignores walls and paths. Same color tiers as ants.
- Every defender can hit them; their difference is movement, not immunity.
- Waves can mix ants and locusts.

Defeated enemies can drop goods, not coins. Those goods can go in a peddler shipment and later serve as
cooking ingredients. Earned gold always comes back with the peddler.

### Bosses

- Bigger monsters from the dungeon's lower floors, attracted by the smell of the farm. They appear in
  specific waves of the wave script.
- Defeating a boss can unlock it as a defender (see Defenders).

## Plants and farming

Farming stays simple; this is not a farming sim.

- A crop's life: planted → grows in stages → harvestable. Harvesting sends the plant back to its first
  growth stage; it does not die. How much one harvest yields depends on the crop.
- For example, an onion blade grows two harvestable blades; harvesting one leaves the plant in place to
  regrow.
- The farmer can also remove a plant to free its plot.
- The **farmer** plants seeds and can harvest too. Both take his time. **Farmer rabbits** harvest on their
  own by default: each claims a distinct ripe crop. Harvested crops go to the inventory, not straight to gold.
- Turning a harvested tomato into seed consumes that tomato, not the live plant. The administrator's seed
  market is a second source of seeds. Seed conversion and the market are later steps.
- A level opens with the farmer busy planting. The first crops ripen soon after and the rabbits start
  harvesting. From there players pick a style: plant and harvest a lot for a big economy, plant just
  enough for a steady loop with the rabbits, or switch between the two and the defense.
- Local danger interrupts harvesting without awarding a crop. Helpers retreat until safe; a distant
  enemy does not stop work. For the player's farmer the penalty is interrupted work, not knockout or death.
- **Later, on larger farms:** Ctrl-click or box-select helpers. Right-click a bed to prioritize all its
  crops, or a plant to prioritize its crop kind in that bed. Finish work already in progress unless
  threatened. If no matching crop is ripe, safe and unclaimed, work elsewhere. Return when matching work
  becomes available. Retreat releases the crop claim but not the assignment; deselection also keeps it.
  Manual dispatch and drawing custom work areas aren't needed for the prototype grid.
- Plant roles:
  - **Sturdy:** high health, low income.
  - **Profitable:** fragile, high income.
  - **Onion blade:** a paid upgrade of an onion. Ants that attack it hurt themselves. It keeps producing
    at a lower rate.
- Crops carry effects that follow the source and matter for cooking: tomatoes speed up mana regeneration,
  onions cure poison, rice gives health, potatoes give agility.
- Crops can also be eaten directly, without cooking. A normal crop gives a **timed** bonus: for example a
  cherry tomato speeds up mana regeneration for a few minutes. Each crop is a choice between a boost now
  and gold when the shipment returns.
- Until the farmer's other stats have a use, bonuses only affect mana, movement speed and action speed.
- A **blessed** crop (see Blue Moon night) gives a **permanent** bonus instead, for example faster mana
  regeneration for good. It is kept only if the level is won, every time the level is won.
- Replaying Blue Moon levels to grow stronger is intended. Later levels can be hard enough that less
  skilled players replay earlier ones first, while skilled players can go straight through.

## Defenders

Animals recruited with gold. Spawn a defender at the center of its territory. Its feet stay inside the
fixed circle; the reach of its attack is measured from the defender itself and can extend beyond the edge.
After a fight it can rest or roam from where it stopped instead of always walking back to the center.

Later, quiet defenders can nap or groom; shortly before a wave, an alert stance warns the player.
Enemies that fight guardians can knock them out instead of removing them permanently. The player can pay
to wake and heal a downed guardian. Eaters do not have to stop and duel every guard they pass.

- The first level offers only the **Knight Bunny**. Recruit as many as you can afford.
- New defenders unlock in one of two ways, chosen per defender when designing levels:
  - **defeat it as a boss** in a wave, then recruit it from the next level on;
  - **finish a specific level**.

| Defender | Role |
|---|---|
| Knight Bunny | Always black-furred, with red eyes. The first and cheapest defender. Carries a wooden mallet. |
| Wolf | A stronger fighter. |
| Red Bear | Red-furred, violet-eyed and upright. Grows bigger and stronger over time or with kills. |
| Poison bee | Slows groups of enemies with poison. |
| Dragon | Later: an expensive premium defender placed anywhere. |

The hive bee does not attack the player's guardians at first. Its calm hover and honey-colored face look approachable;
angular wings and a visible violet stinger hint at danger without giving it the lunging posture of a raider.

The Knight Bunny has the same compact body and long bare ears as the rabbit farmhands, without a shield,
cap or cape. Its mallet head is a short wooden cylinder set crosswise on the handle. One circular end is flat;
a small tapered wooden peg sticks straight out from the center of the opposite end, not from the handle.
The Red Bear carries a plain, straight wooden stick that can lengthen on demand. At rest it looks like an
ordinary walking stick.

The crystal is unguarded unless the player defends it.

## The farmer

- The player's character is a human farmer, distinct from the rabbit farmhands. No name. Weak, as in the source.
- Mouse-driven: the farmer walks where you click. Keyboard shortcuts trigger actions and spells.
- **Never attacks**, at least until farmer combat is designed.

### Actions

Always available. They cost no mana and use no spell slot, but they take the farmer's **time**, and his
time is the main resource of a level: time spent on one action is time not spent planting or harvesting.

- **Plant** seeds in a free spot in a bed.
- **Harvest** a ripe crop.
- **Pet** a defender: the farmer walks to it and pets it for a moment. While petted, it briefly stops
  attacking. Petting before a Blue Moon calms it (see Blue Moon night).
- **Cook:** pick crops from the inventory, consume them, and give every defender a timed buff. A known
  recipe (for example potato and rice) is stronger and gets recorded once discovered.
- **Eat** a crop directly, without cooking.
- **Ship** selected goods with the peddler and receive the gold when he returns.

### Spells

- Bought or unlocked, and they use **mana**. Casting also takes the farmer's time.
- **Growth Boost** is the first spell, known from the first level: crops in a small area around the cast
  grow faster for a while.
- Up to **4 spell slots**, from three families that support playing as an attacker, a pacifist or an
  economist:
  - **Attack:** later, behind conditions (for example a dagger, lightning or a fireball).
  - **Passive.**
  - **Harvest:** for example faster growth or bigger yields.

### Equipment

Later feature: raises stats such as strength.

## The lucky peddler cat

The peddler sells the farm's goods on lower floors and recruits Knight Bunnies. The shipment is a
prototype feature; returned bonus items, bodyguard combat, ranks and luck are later features.

- The green-eyed cat wears a dark green cape. He gathers his cargo in a soft purple magical cloth sack and pulls
  its drawstrings closed. He has no fixed shop or market stall.
- Handing over goods removes only the chosen cargo from inventory. Starting gold and gold from earlier
  trips remain in the purse; the expected payment is not spendable until the cat gets back.
- While he is away he cannot accept more cargo or recruit defenders. A timer shows when he returns.
- Later he can return with items as well as gold, some unidentified.
- On the map he follows the farmer and paw-boxes any monster in a small area around him: the farmer's
  little bodyguard. While the peddler is away, the farmer is unprotected.
- Click the peddler, or use a small menu, to sell and send him away.
- **Rank** (bronze → silver → gold) comes from the total gold he has paid across all levels. A badge centered
  at the neck of his cape shows his rank by its metal. Higher ranks buy more crops and find more and better items.
- A **luck roll** on every trip means even a bronze peddler sometimes brings back something excellent.
- Later: ambushes on his trips, and paying for an escort.

## The dragon (administrator)

Later feature: an always-available menu. Offer harvested crops to:

- identify an unknown item
- learn a new spell
- reveal a hidden unlock condition (you still have to meet it)

## Blue Moon night

A wave-script event, zero or more per level, shown in advance on the timeline.

- **Defenders rampage:** they get stronger and their action area grows beyond the normal placement budget.
  A rampaging defender hits everything in its area, enemies, plants and other
  defenders. A rampage cannot be stopped once started.
- **Calm:** a defender petted before the Blue Moon stays calm. It does not rampage and gets no boost.
  Petting trades power for safety.
- **Preparing costs time, not mana.** Calming every defender is possible, but each one takes the farmer
  away from planting and harvesting before the Blue Moon.
- **Placement is the skill:** put the defenders you will let rampage where their grown area reaches no
  plants or friends.
- Some crops become **blessed**: better ingredients, a better price, and a permanent farmer bonus when
  eaten.
- Enemies get stronger.
- It is the game's visual showcase: moonlight, a blue tint, glowing crops.

## Progression

- **Within a level**, the shop sells defenders, plants, spells and equipment. Gold, crops, placements,
  purchases and the peddler's unfinished trips are lost when the level ends.
- **Kept between levels:** player level, unlocks, identified items, discovered recipes and conditions, and
  the peddler's rank.
- Progress widens the shop's choices. The only permanent power comes from eating blessed crops, kept on a
  win.
- Some spells and items are available from the start.
- **Hidden unlocks:** higher-tier content shows as "???" with a vague hint (for example "own N crops" or
  "recruit a Red Bear"). Meeting the condition unlocks it and reveals the condition in the catalogue.
- **End of level:** the results screen also shows what was unlocked: new recipes cooked, items found,
  spells and defenders. Discovering new content is how the player feels progress.

## Look and sound

- Cozy, colorful low-poly 3D from an angled top-down camera. Ground, paths, crops, trees, buildings, farmers,
  defenders and enemies share visible facets and matte cartoon shading. Soften corners on muzzles and paws
  enough to read expressions; keep the ears and stance recognizable at gameplay distance without realistic fur.
- Show abundance through long rows, not oversized produce: a tomato fits in the human farmer's hand.
  Leave open grass for defenders. The farm's tree is the Queen Bee's hive tree, not an apple orchard.
- Match new models to the existing cast at the gameplay camera distance: use the same scale of facets and the
  same matte palette. Distinguish a tougher enemy by posture and silhouette, not by adding finer surface detail.
- Visual effects: cartoon shading, an enemy tier tint, the Red Bear's growth glow, range rings during
  placement, the Blue Moon.
- Music: a light, ukulele-led farming theme that becomes more energetic during waves. The ukulele parts
  are played and recorded for the game.

## Stages

Core systems come first; optional ones are added once the core is fun. Cooking is the last optional
system because it reuses the inventory and unlocks.

### Prototype

The merged first playable prototype uses simple shapes, single-plant plots, immediate sales and
permanent guard rings. The next three steps are separate changes, each leaving the game playable:

1. **[One peddler trip](https://github.com/alekece/bevy-tdfd/issues/18).** Press `S` to choose a cargo
   quantity for each good the peddler buys, then confirm or cancel. With three tomatoes, sending two
   leaves one available and adds no gold at departure. The HUD shows the agreed payment and time left;
   the promised amount is paid exactly once on return. An empty or cancelled shipment does nothing.
   The chooser replaces an unpaid placement preview and takes input without pausing the level. If a
   selected quantity is no longer available, let the player revise it; don't silently send a smaller cargo.
   No recruitment can start or finish while the peddler is away.
   Keep the difficulty's starting resources unchanged. Proposed first balance: a fixed ten seconds of
   level time, authored in RON. Prices and duration are fixed for the level. This slice keeps the current
   four-minute level clock: warn before dispatch if the trip would outlast it. Pay trips due on the final
   tick before resolving the outcome. Unfinished trips end with the level; replay never collects them.
2. **[Planting beds and automatic harvest](https://github.com/alekece/bevy-tdfd/issues/17).** Author
   rectangular beds by position and number of rows and columns. Right-click orders the farmer as today:
   within a bed the preview and planting use the same snapped cell. A crop's footprint is set by its
   recipe, not its current visual size. Adjacent footprints can touch but never overlap, cross a lane
   or spill outside the soil. Check again when planting finishes; a rejected order costs no seed.
   The farmer still starts with an order to plant the first spot. Helpers keep their automatic selection
   of ripe, unclaimed crops and their existing retreat from nearby enemies; no group orders or new AI.
3. **[Defender Area](https://github.com/alekece/bevy-tdfd/issues/19).** A quiet ivory rim marks each post's actual
   guard radius, even while the defender is elsewhere. Hover brightens the ward. When hiring, existing wards stay
   visible and a separate preview shows whether the new defender fits; a broken terracotta outline means blocked.
   The clear center keeps the farm readable. Crops and actors hide the ground mark without taking on its color.
   Adapt the ward to follow slopes when the first non-flat level is introduced.

Instant payment would remove the decision of when to send the peddler away. Allowing planting anywhere
would remove the level designer's choice of where planting is possible. Visible wards let the player spot gaps
without having to hover every defender. All three steps work with the existing terrain and placeholder characters.

### Vertical slice

One polished level, final models and shading, sound and music, inventory and selling, a playable farmer
with two spells, and the results screen.

### Alpha

All plants, enemies and defenders including the dragon, four spells, multiple paths, Blue Moon, and
cooking.

### Beta

Player levels, unlocks, the peddler's ranks and luck, balancing, and polish.

### Deferred until the core loop is fun

The dragon's administrator services, unidentified items and identification, equipment, hidden unlock
conditions, and attack spells are not part of the prototype. Revisit them after the core
farming-defense loop is playable and enjoyable.

The peddler's ranks and luck are also later progression features. Hidden unlocks, equipment and the
dragon's services are not required for the first polished level.

A possible post-campaign **Endless Harvest** has no final wave. Increasing pressure and announced
Blue Moons test how long the crystal survives; score by active survival time. The number of campaign
levels, procedural generation and unlock timing are not decisions for the prototype.

## Open questions

Proposals are suggestions, not decisions.

- **Score.** Two options: a formula counting gold earned (not gold held), the crystal's remaining health
  and the defenders used; or a simple rating from the crystal's health alone (100%: full success,
  50 to 99%: partial success, below 50%: low success).
- **Trip balance.** Playtest the fixed trip duration before deciding whether larger shipments take longer.
- **Blue Moon warning.** Either a short warning of about 10 to 13 seconds, or only the timeline showing it
  coming. To settle by playtesting.
- **Action durations.** How long planting, harvesting and petting take sets how hard Blue Moon preparation
  is; to tune by playtesting.
- **Eating other crops.** Only the tomato's effect is decided; the others are open.
- **Bonus sizes and durations.** Timed bonuses last about 2 to 5 minutes; exact values and the size of
  permanent bonuses come from playtesting.
- **Mana pool.** Mana regenerates over time; the starting pool and base regeneration rate are open.
- **Wolf's role.** Only named so far; its stats and specialty are undecided.
- **Blue Moon stage.** Placed in the alpha here; confirm.
