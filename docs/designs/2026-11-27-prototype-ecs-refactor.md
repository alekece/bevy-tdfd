# Prototype refactor: ECS composition

Status: approved for implementation (autopilot, 2026-11-30); the decisions marked "my call" are listed in the PR.
Issue: [#16](https://github.com/alekece/bevy-tdfd/issues/16). Builds on the first playable prototype (#11).

## Why

The first refactor moved content into RON recipes and behaviour components, but a review of it showed that it
still does not use ECS the way it is meant to be used:

- **State lives in enums, not in components.** `Intent`, `FarmerOrder` and `RabbitTask` each hold a whole state
  machine. Adding a behaviour means editing the enum and every `match` on it.
- **Plugins are coupled through each other's components.** Targeting reads `Melee` and writes `Intent::Approach`,
  so choosing a target also means walking to it: a stationary attacker or a ranged one cannot exist.
- **Plugins own several responsibilities.** `combat` owns health and melee; `economy` owns gold, the inventory and
  trade; `farming` owns the farmer, the rabbits, harvesting, fleeing, mana, eating and Growth Boost; `content`
  owns recipe types, spawning, visuals and storage; `map` validates every other plugin's data.
- **Every timer is ticked by hand**, with its own rule for when it advances (`Melee`, rabbit work, farmer work,
  boosts, bonuses).
- **Modifiers are one-offs.** `Boosted` and `RegenerationBonus` are two copies of "multiply a value for a while".
- **Simulation and presentation are mixed.** The guard plugin spawns rendered rings; growth swaps materials.
- **`main.rs` lists modules and plugins** instead of only starting the app.

## Goals

- Same gameplay as today: farmer, two rabbits, tomato, Growth Boost, eating, selling, green ants, Knight Bunny,
  waves, timeline, win and loss, hot reload rules, validation errors.
- **State is components that come and go.** An entity has a target when it has `Target`, harvests when it has
  `Harvesting`, is boosted when a modifier points at it. Short-lived states use `SparseSet` storage.
- **One mechanic, one module, one plugin.** A mechanic owns one behaviour and never names game content.
- **Adding is not editing.** A new enemy, defender or crop is RON only. A new behaviour (ranged attack, slow, heal)
  is a new mechanic plus one optional recipe field; no existing mechanic changes.
- **Timers are a mechanic**: a plugin per timer type ticks it by its own rule and announces when it finishes.
- **Stats and modifiers are a mechanic**: growth rate, mana regeneration, walking speed and melee damage are stats;
  boosts and eating effects are timed modifiers.

## Non-goals

- No new content or mechanics: no ranged attacks, Blue Moon, locusts, cooking or peddler trips.
- No change to visuals or controls.
- No per-entity paths: the level still has one path (my call, see Shortcuts).

## Anti-goals

- A mechanic that names `Ant`, `KnightBunny`, `tomato` or reads another mechanic's private data.
- One "state" enum per agent that every behaviour has to `match`.
- A generic effect or ability engine with no second use.

## Approaches considered

1. **Components as state, mechanics per behaviour, phases for order (chosen).** Each behaviour is a small set of
   components plus systems that select entities with `With`/`Without`. Systems never `match` on another plugin's
   state. Cost: entities move between archetypes when states change; `SparseSet` storage makes that cheap.
2. **Keep one intent enum per agent, split the plugins only.** Smallest change, but every new behaviour edits the
   enum. Rejected by the user.
3. **`Target(Option<Entity>)` and other always-present components.** No archetype moves, but no `With`/`Without`
   filtering and no `Add`/`Remove` reactions. Rejected.

## Architecture

### Layout

```text
src/main.rs            window and `GamePlugins`, nothing else
src/lib.rs             module list and the `GamePlugins` plugin group
src/mechanics.rs       `Phase` sets and `MechanicsPlugins`; generic mechanics live in src/mechanics/
src/game.rs            `GameState`, `LevelStatus`, `LevelClock`, `GameSet`, difficulty, timeline; gates phases
src/level.rs           the level asset: load, validate, copy sections, hot reload (src/level/validate.rs)
src/map.rs             path, plots, spawner, crystal, peddler
src/content.rs         recipes and spawning (src/content/{agent,crop,visual,effect}.rs)
src/waves.rs, src/farmer.rs, src/rabbits.rs, src/spells.rs, src/recruiting.rs   game plugins
src/visuals.rs         presentation of simulation state: crop growth look, guard area rings
src/hud.rs, src/level_flow.rs, src/stage.rs
src/testing.rs         headless test app (`cfg(test)`)
```

`AppState` becomes `GameState` (user's request). `GroundPosition` moves to `mechanics::movement`.

### Schedule

Mechanics own a generic pipeline, `mechanics::Phase`, chained in `FixedUpdate` by `PhasePlugin`:

| Phase | What happens |
|---|---|
| `Spawn` | new entities enter (waves) |
| `Choose` | agents pick a target (targeting, auto-harvest) |
| `Steer` | fallback destinations for agents with nothing better to do (path, home) |
| `Override` | behaviours that overrule the others (flee) |
| `Move` | agents move |
| `Constrain` | positions are corrected after moving (guard leash) |
| `Progress` | continuous processes advance (growth, mana regeneration) |
| `Sense` | states derived from the new world (`InReach`, `Harvesting`, arrived at work) |
| `Tick` | timers advance and announce when they finish |
| `React` | reactions to finished timers (strike, harvest, plant, cast, expire) |
| `Resolve` | consequences (damage, deaths) |

Priority between behaviours is the phase order, not knowledge of each other: a steering fallback only acts on
entities without `MoveTo`, an override runs later and wins, and pursuit wins over `MoveTo` inside `Move`.
`Progress` runs before `Sense`, so a crop that ripens this tick can be harvested this tick.

`game.rs` adds its own `GameSet::Clock` before `Spawn` and `GameSet::Outcome` after `Resolve`, and gates every
phase with `in_state(GameState::InLevel)` and `LevelStatus::Running`. Mechanics never order themselves against
other plugins: they pick a phase. Inside a phase, a mechanic orders its own systems with `.chain()`. Bevy inserts
the sync points between ordered systems, so components added in one phase are visible in the next.

### Mechanics (generic, `src/mechanics/`)

Each mechanic registers what it owns, including the `TimerPlugin` and `StatPlugin` of the timer and stat types
it owns: a type has exactly one owner, so nothing is registered twice. Shared plugins (`PhasePlugin`,
`LifetimePlugin`) come from `MechanicsPlugins`. Adding a mechanic never edits another one.

**timer**: `TimerPlugin<T, F = ()>` for any `T: Component + DerefMut<Target = Timer>`.

```rust
TimerPlugin::<MeleeCooldown>::default()
    .active_when::<With<InReach>>()   // per-entity query filter; default: always active
    .when_idle(WhenIdle::Pause)       // Pause | Reset | Continue
```

- Ticks in `Phase::Tick`. An entity matching `F` advances; any other one applies `WhenIdle`.
- Writes a `TimerFinished<T> { entity }` message each time a timer finishes (`times_finished_this_tick` for
  repeating timers). Whether it repeats is the `Timer`'s own `TimerMode`. At 64 ticks per second and intervals of
  half a second or more this is at most once per tick, as today.
- Also owns `Lifetime(Timer)`: an entity despawns when its lifetime finishes (`LifetimePlugin`).

**stat**: `Stat<S> { base, value }` where `S` is a marker type owned by the mechanic that reads it
(`MoveSpeed`, `MeleeDamage`, `GrowthRate`, `ManaRegeneration`).

- A modifier is an entity: `ModifierOf(target)` (relationship, `linked_spawn` on `Modifiers` so modifiers die
  with their target), `Multiplier<S>(f32)`, `ModifierKey(String)` and usually a `Lifetime`.
- `StatPlugin<S>` recomputes `value = base × product of multipliers` (`Stat::recompute`) in observers on
  `Add`/`Remove` of `Multiplier<S>`: modifiers change rarely, so no system polls them. `Remove` observers run before
  the component is gone, so that recomputation excludes the departing modifier explicitly.
- A new modifier with the same key on the same target replaces the old one (refresh, no stacking), which is the
  prototype's behaviour for re-casting and re-eating.

**movement**: `Stat<MoveSpeed>`, `MoveTo(Vec2)` (SparseSet, removed on arrival), `Pursue { distance }`,
`Home(Vec2)`, `FollowPath { next }` with the `PathWaypoints` resource, `Bounds` resource, `GroundPosition`.

- `Move`: an entity with `Target` and `Pursue` walks to its target and stops `distance` away; otherwise an entity
  with `MoveTo` walks to the point. Pursuit wins, so a fallback destination never hides a target.
- `Steer`: a path follower without `MoveTo` gets its next waypoint; an entity with `Home` and no `MoveTo` that is
  away from home gets `MoveTo(home)`. Neither needs to know about targets.

**targeting**: `Tags`, `Targets::{Anyone, Only([..])}` (order is priority), `Sight { radius }`,
`SightAnchor(Vec2)` (sight measured from a fixed point, such as a guarded home),
`Target(Entity)`: a SparseSet relationship whose target holds `TargetedBy`, and `Distracted` (SparseSet): an agent
busy with something more urgent does not choose targets, by any behaviour.

- `Choose`: an agent with `Targets` and `Sight` keeps a valid target, otherwise takes the nearest of the highest
  priority, otherwise loses `Target`. Never itself, and never while `Distracted`.
- Despawning a targeted entity removes `Target` from everyone pointing at it (Bevy relationship hooks), so no
  system checks for dead targets.
- Choosing a target does nothing else: walking to it is `Pursue`, hitting it is `Melee`.

**guard**: `Guard { radius }` requires `Home`. `Constrain`: held inside the area around home after movement.
`Guard::overlaps` for placement. No rendering.

**health**: `Health`, the `Damage` message, damage and despawn in `Resolve`.

**melee**: `Melee { range }`, `Stat<MeleeDamage>`, `MeleeCooldown(Timer)` (repeating), `InReach` (SparseSet).

- `Sense`: `InReach` while the target is within `range`.
- Registers `TimerPlugin::<MeleeCooldown>` active `With<InReach>`, `WhenIdle::Pause`: the prototype's rule that the
  attack timer only advances in reach.
- `React`: on `TimerFinished<MeleeCooldown>`, an attacker still in reach sends `Damage`.

**flee**: `Flee { from: Targets, radius }`. `Override`: the nearest matching entity closer than
`radius` makes the agent drop its `Target`, become `Distracted` and take `MoveTo` away from it, clamped to
`Bounds`. Once safe, flee removes `Distracted` and its `MoveTo`, so a fleeing agent claims nothing meanwhile.

**growth**: `Growth` (progress), `Stat<GrowthRate>` (base 1), `Ripe` (added when grown, removed when harvested).
`Progress`: progress advances by `delta × rate`.

**harvest**: `Harvestable { item, amount }`, `Harvester { reach, duration }`, `Harvesting(Timer)`
(SparseSet, one-shot), `AutoHarvest`, the `Harvested { harvester, item, amount }` message.

- `Choose`: an `AutoHarvest` harvester without a target, and not `Distracted`, takes the nearest `Ripe` harvestable
  that no other harvester targets (`TargetedBy`, plus the targets chosen earlier in the same pass, since inserts are
  deferred). A harvester drops a target that is harvestable but no longer ripe; other targets (an enemy) are left
  alone.
- `Sense`: add `Harvesting(Timer)` while the target is ripe and within reach; removing it on interruption
  discards progress. Its timer duration comes from `Harvester`.
- `React`: on `TimerFinished<Harvesting>`, if the crop's `Growth` is still ripe (checked on the component, so
  two harvesters finishing in the same tick cannot both collect), reset it, remove `Ripe` and `Target`, remove
  `Harvesting`, and write `Harvested`.
- Both automatic and manual selection ignore a ripe crop already targeted by any `Harvester`, so one crop has
  one worker at a time.

**inventory**: `Inventory` component (item id → count, ordered), on whoever holds items.

**trade**: `Gold` component, `Trade { buys, sells }` component (gold per item), the `Sell { seller, trader }`
event: the trader buys every item it lists from the seller's inventory and pays the seller's gold.

**mana**: `Mana { current, max }`, `Stat<ManaRegeneration>`; regenerates in `Progress`.

### Game plugins

They compose mechanics and may name game content where the rule needs it.

- **farmer**: spawns the farmer as `Farmer`, `Stat<MoveSpeed>`, `Mana`, `Inventory` (starting seeds), `Gold`
  (starting gold), `Harvester` with `Pursue`. Right click: walk (`MoveTo`), plant (`MoveTo` + `Planting { plot }`
  + `PlantWork`, active once arrived) or harvest (`Target` the ripe crop).
  - **Busy**: a `Busy` marker (SparseSet) refuses new orders ("The farmer is busy"). Each action owns it: planting
    adds it on arrival and removes it when done; spells add it when casting starts and remove it when done;
    harvesting adds it while the farmer has `Harvesting`. A new action adds and removes `Busy`; the order check
    never changes.
  - **Replacing orders**: an accepted order (walk, plant, harvest, cast) first cancels the pending one with
    `EntityCommands::cancel_orders` (removes `MoveTo`, `Target`, `Planting`, `PlantWork`), so a walk order is never
    hidden by an old target.
  - `E` eats the first edible item and applies its effect, keyed `eat:{item}` so eating the same item refreshes
    its effect and different items stack. Every `Harvested` item, by the farmer or a rabbit, goes
    to the farmer's inventory.
- **rabbits**: spawns farmer rabbits as `FarmerRabbit`, `Home`, `Stat<MoveSpeed>`, `Harvester`, `AutoHarvest`,
  `Pursue`, `Flee`. No rabbit system: they are only composition.
- **spells**: spells are data (`SpellsConfig`, by id). Each spell's key triggers the generic `Cast { spell }`
  event: cancel pending orders, add `Busy` and a `Casting` timer; on finish, spend mana, apply the spell's effect,
  keyed `spell:{id}`, to every entity whose `Tags` match the spell's `targets` within its radius of the farmer,
  remove `Busy`. Growth Boost (`G`, crops) is one entry in RON.
- **content**: recipes and spawning, split into `agent`, `crop`, `visual` and `effect` modules. Each recipe type
  validates itself. `Effect { stat, multiplier, duration }` with `StatKind::{GrowthRate, ManaRegeneration,
  MoveSpeed, MeleeDamage}` spawns a keyed modifier, so eating and spells are data. A multiplier is positive and
  at most 100, so scaled durations stay representable.
- **map**: spawns the path, plots, spawner, crystal (`Tags(["crystal"])`, `Health`) and the peddler with its
  `Trade` from the level.
- **waves**, **recruiting** (reads the peddler's `Trade` and the farmer's `Gold`), **level_flow**, **hud**
  (reads the farmer's components), **stage** (inserts `Bounds`).
- **visuals**: crop scale and ripe material from `Growth` and `Ripe`; a guard area ring per `Guard`, tied to it by
  a `linked_spawn` relationship.

### Recipes

```ron
enemies: {
    "green_ant": (
        health: 3.0, speed: 2.0, sight: 3.0,
        targets: Only(["crop", "crystal"]),
        movement: FollowPath,
        pursue: Some(0.65),
        melee: Some((damage: 1.0, range: 0.65, interval: "1500ms")),
        visual: (shape: Sphere(radius: 0.35), color: (0.1, 0.48, 0.16)),
    ),
},
crops: {
    "tomato": (
        health: 3.0, growth_time: "25s", yield: 1,
        eat: Some((stat: ManaRegeneration, multiplier: 3.0, duration: "1m")),
        visual: (...),
    ),
},
```

Spawning a melee recipe adds `Melee`, `MeleeCooldown` and `Stat<MeleeDamage>`. `pursue: Some(distance)` (required
field, non-negative world units) adds `Pursue`, stopping `distance` from the target; `pursue: None` makes a
stationary agent that only hits or watches what comes to it. The distance is explicit so a new capability (a ranged
attack) needs no change to how pursuit is spawned. Each optional capability is an `Option` field whose type knows
which components it inserts, so a new capability is a new field and a new type.

Other level sections: `farmer` (speed, action time, mana), `seed` (`item` and `crop`: planting consumes one
`item` and plants `crop`), `rabbits` (count, speed, harvest time, flee radius, `flee_from`), `spells` (by id:
`key` letter, mana cost, cast time, radius, `targets`, `effect`), `trade`, `waves`, `map`, `difficulties`,
`timeline`. For example:

```ron
spells: {
    "growth_boost": (
        key: 'G', mana_cost: 4.0, cast_time: "1500ms", radius: 3.5,
        targets: Only(["crop"]),
        effect: (stat: GrowthRate, multiplier: 3.0, duration: "15s"),
    ),
},
```

The key is a letter (Bevy's `KeyCode` is not deserializable without its `serialize` feature); validation names
the field for a key that is not a letter, a negative cost and non-positive cast time, radius or multiplier.

### Data, validation and hot reload

Unchanged rules: recipes update on every valid reload (deferred while the running level uses a removed id);
other sections are copied when a level starts; live entities keep spawn-time values; errors name the field.
Validation moves next to each type (`impl Validate`), with the shared `Validate` trait and `LevelError` in
`level/validate.rs`.

### Policy

AGENTS.md and REVIEW.md change with this design, so the next steps follow it:

- The "one decision per tick, a small state component picks its intent" rule becomes: state is components that
  come and go (short-lived ones as `SparseSet`); a behaviour selects entities by the components it needs and never
  matches on another behaviour's state; priority comes from the phase order.
- A component timer ticks through `TimerPlugin<T>`; the owning plugin reacts to `TimerFinished<T>`. One
  `TimerPlugin` per timer type: registering a second one panics.
- A temporary change to a number is a modifier entity on a `Stat<S>`.
- Generic plugins live under `src/mechanics/`; game plugins at the top of `src/`.
- REVIEW.md: an enum holding an agent's behaviour state, or a mechanic matching on another one's state, is
  blocking.

### Shortcuts

- One path for the level (`PathWaypoints` resource): make paths entities when a level has two.
- The `Placement` UI mode stays a resource: it is player input state, not an entity's state.

## Extension checks

The implementation is done when each of these needs only the listed changes:

| Addition | Changes |
|---|---|
| A red ant, a big bunny, a carrot | RON only |
| An eating or spell effect on another existing stat | RON only |
| A ranged attack | a `ranged` mechanic (timer, projectile with `Lifetime`, `Damage`) + an optional recipe field |
| A slowing spell | RON only: a spell in `spells` targeting enemies with an effect on `MoveSpeed` |
| A stationary tower that shoots what it sees | recipe with `pursue: None`; ranged mechanic as above |
| A stationary melee defender | RON only (`pursue: None`), sight close to melee range (it keeps a target in sight) |
| A defender that also harvests | RON or composition only: harvesting leaves non-crop targets alone |

## Tests

Headless tests for each mechanic in isolation (only `PhasePlugin` and the mechanic under test), plus the game
rules ported from today. New cases:

- timer: active filter; `Pause`, `Reset` and `Continue` when idle; once vs repeating; `TimerFinished` count.
- stat: multipliers multiply; a modifier expires with its lifetime; same key refreshes; modifiers die with their
  target.
- targeting: a despawned target removes `Target`; choosing a target does not move the agent; a `Distracted` agent
  chooses nothing.
- movement: pursuit wins over `MoveTo`; path and home fallbacks.
- melee: cooldown only advances in reach; no damage when out of reach at the finish tick.
- flee drops the target and wins over steering; the guard leash holds after movement; a fleeing rabbit leaves
  the crop to another rabbit.
- a `Distracted` harvester chooses no crop; harvesters do not share a target, even when choosing in the same pass;
  two finishing on the same tick collect once; a crop ripening this tick is harvested this tick; harvest resets
  growth and removes `Ripe`.
- stat: removing one of two modifiers keeps the other.
- farmer: busy rule; a walk order cancels a pending harvest; harvested items go to the farmer's inventory; eating
  applies the effect; seeds are items.
- trade: selling to the peddler entity.
- spells: a spell key that is not a letter and a multiplier above 100 are field-named level errors; a second
  `TimerPlugin` for the same timer type panics.
- Every existing test keeps its meaning.

## References

- [Bevy relationships](https://docs.rs/bevy/0.20.1/bevy/ecs/relationship/index.html)
- [Bevy component storage](https://docs.rs/bevy/0.20.1/bevy/ecs/component/trait.Component.html#choosing-a-storage-type)
- [Bevy `Timer`](https://docs.rs/bevy/0.20.1/bevy/time/struct.Timer.html)
- [Unity DOTS enableable components](
  https://docs.unity3d.com/Packages/com.unity.entities@1.0/manual/components-enableable.html), the same
  "state as presence" idea
