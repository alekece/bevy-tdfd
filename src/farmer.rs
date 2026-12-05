//! The farmer: the player's character, its orders, inventory, gold and mana.
//!
//! Owns the [`FarmerConfig`] and [`SeedConfig`] sections of the level, the [`Farmer`] marker and
//! the farmer's orders. The farmer is only composition: movement walks it ([`MoveTo`], [`Pursue`]),
//! harvest picks its [`Target`] crop, mana regenerates its [`Mana`], and it holds the [`Inventory`]
//! and [`Gold`] that trade and recruiting use.
//!
//! - Right click ([`OrderAt`]): walk, plant on free soil, or harvest a ripe crop. Shift + right
//!   click ([`RemoveAt`]): remove a crop, ripe or not. An accepted order cancels the pending one
//!   ([`CancelOrders`]); a [`Busy`] farmer refuses new orders. Each action owns `Busy`: planting and
//!   removing from arrival to the end of the work, harvesting while [`Harvesting`], spells while
//!   casting.
//! - Planting consumes one seed item and plants the seed's crop recipe, in [`Phase::React`].
//! - Removing despawns the crop, in [`Phase::React`]: no harvest and no seed back. Its
//!   [`PlantedArea`] goes with it, freeing the cells, and despawning drops every [`Target`] on it.
//! - Every [`Harvested`] item, by anyone, goes to the farmer's inventory in [`Phase::Resolve`].
//! - `E` ([`Eat`]) applies the effect of the first edible item.

use std::time::Duration;

use bevy::prelude::*;
use serde::Deserialize;

use crate::beds::{PlantedArea, PlantingSites};
use crate::content::{Crop, RecipeVisuals, Recipes};
use crate::game::{DifficultySettings, GameSet, GameState, SelectedDifficulty};
use crate::level::validate::{LevelError, LevelValue, Validate};
use crate::map::MapLayout;
use crate::mechanics::Phase;
use crate::mechanics::growth::Ripe;
use crate::mechanics::harvest::{Harvested, Harvester, Harvesting};
use crate::mechanics::inventory::Inventory;
use crate::mechanics::mana::{Mana, ManaRegeneration};
use crate::mechanics::movement::{GroundPosition, MoveSpeed, MoveTo, Pursue};
use crate::mechanics::stat::Stat;
use crate::mechanics::targeting::{Target, TargetedBy};
use crate::mechanics::timer::{TimerFinished, TimerPlugin, WhenIdle};
use crate::mechanics::trade::Gold;
use crate::stage::CursorGround;

/// How close the farmer gets to a crop to harvest it, in world units.
const REACH: f32 = 0.6;
const FARMER_COLOR: Color = Color::srgb(0.85, 0.55, 0.3);

/// Farmer values of a level.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FarmerConfig {
    /// Walking speed, in world units per second.
    pub speed: f32,
    /// Time the farmer spends planting, removing or harvesting.
    #[serde(with = "humantime_serde")]
    pub action_time: Duration,
    pub mana: ManaConfig,
}

impl Validate for FarmerConfig {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.action_time.positive(&format!("{field}.action_time"))?;
        self.speed.positive(&format!("{field}.speed"))?;
        self.mana.validate(&format!("{field}.mana"))
    }
}

/// The farmer's mana pool.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManaConfig {
    pub max: f32,
    /// Mana regained per second.
    pub regeneration: f32,
}

impl Validate for ManaConfig {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.max.positive(&format!("{field}.max"))?;
        self.regeneration
            .non_negative(&format!("{field}.regeneration"))
    }
}

/// What the farmer plants: one `item` from the inventory becomes the `crop` recipe.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeedConfig {
    /// Inventory item consumed by planting; starting seeds are this item.
    pub item: String,
    /// Id of the crop recipe planted.
    pub crop: String,
}

/// The player's farmer.
#[derive(Component, Debug)]
pub struct Farmer;

/// The farmer is on its way to this footprint or working there after arrival.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[component(storage = "SparseSet")]
struct Planting(PlantedArea);

/// The farmer is on its way to this crop or removing it after arrival.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[component(storage = "SparseSet")]
struct Removing(Entity);

/// Time planting or removing takes, advancing once the farmer arrived at the plot.
#[derive(Component, Debug, Clone, Deref, DerefMut)]
pub struct FieldWork(Timer);

impl FieldWork {
    fn new(duration: Duration) -> Self {
        Self(Timer::new(duration, TimerMode::Once))
    }
}

/// The farmer is in the middle of an action and refuses new orders.
#[derive(Component, Debug)]
#[component(storage = "SparseSet")]
pub struct Busy;

/// The player orders the farmer at `position`: walk, plant or harvest.
#[derive(Event, Debug, Clone, Copy)]
pub struct OrderAt {
    pub position: Vec2,
}

/// The player orders the farmer to remove the crop at `position`.
#[derive(Event, Debug, Clone, Copy)]
pub struct RemoveAt {
    pub position: Vec2,
}

/// The farmer eats the first edible item of its inventory.
#[derive(Event, Debug)]
pub struct Eat;

/// Meshes and materials of the farmer.
#[derive(Resource, Debug)]
struct FarmerAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

impl FromWorld for FarmerAssets {
    fn from_world(world: &mut World) -> Self {
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Capsule3d::new(0.3, 0.7));

        Self {
            mesh,
            material: world
                .resource_mut::<Assets<StandardMaterial>>()
                .add(FARMER_COLOR),
        }
    }
}

/// Cancels a pending order of the farmer.
pub trait CancelOrders {
    /// Removes every pending order: a destination, a target and an unstarted planting or removal.
    fn cancel_orders(&mut self) -> &mut Self;
}

impl CancelOrders for EntityCommands<'_> {
    fn cancel_orders(&mut self) -> &mut Self {
        self.remove::<(MoveTo, Target, Planting, Removing, FieldWork)>()
    }
}

/// Spawns the farmer and runs its orders.
pub struct FarmerPlugin;

impl Plugin for FarmerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(
            TimerPlugin::<FieldWork>::default()
                .active_when::<(Or<(With<Planting>, With<Removing>)>, Without<MoveTo>)>()
                .when_idle(WhenIdle::Pause),
        )
        .init_resource::<FarmerAssets>()
        .add_observer(order_at)
        .add_observer(remove_at)
        .add_observer(eat)
        .add_observer(busy_while_harvesting)
        .add_observer(free_after_harvesting)
        .add_systems(OnEnter(GameState::InLevel), spawn_farmer)
        .add_systems(
            Update,
            (order_farmer, request_eating).in_set(GameSet::Input),
        )
        .add_systems(
            FixedUpdate,
            (
                start_field_work.in_set(Phase::Sense),
                (plant, remove_crop).in_set(Phase::React),
                collect_harvests.in_set(Phase::Resolve),
            ),
        );
    }
}

fn spawn_farmer(
    mut commands: Commands,
    config: Res<FarmerConfig>,
    seed: Res<SeedConfig>,
    layout: Res<MapLayout>,
    recipes: Res<Recipes>,
    difficulties: Res<DifficultySettings>,
    difficulty: Res<SelectedDifficulty>,
    assets: Res<FarmerAssets>,
) {
    let starting = difficulties.starting_resources(difficulty.0);
    let mut inventory = Inventory::default();

    inventory.add(&seed.item, starting.seeds);

    let mut farmer = commands.spawn((
        Name::new("Farmer"),
        Farmer,
        Stat::<MoveSpeed>::new(config.speed),
        Mana::full(config.mana.max),
        Stat::<ManaRegeneration>::new(config.mana.regeneration),
        inventory,
        Gold::new(starting.gold),
        Harvester {
            reach: REACH,
            duration: config.action_time,
        },
        Pursue { distance: REACH },
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.material.clone()),
        Transform::from_translation(layout.farmer_start.on_ground()),
        DespawnOnExit(GameState::InLevel),
    ));

    if let Some(site) = recipes
        .crops
        .get(&seed.crop)
        .and_then(|recipe| layout.opening_site(recipe.footprint))
    {
        farmer.insert((
            MoveTo(site.0.center()),
            Planting(site),
            FieldWork::new(config.action_time),
        ));
    }
}

/// Right click: order the farmer at the cursor; with Shift, remove the crop there.
fn order_farmer(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    cursor: Res<CursorGround>,
) {
    if !mouse.just_pressed(MouseButton::Right) {
        return;
    }

    let Some(position) = cursor.0 else {
        return;
    };

    if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        commands.trigger(RemoveAt { position });
    } else {
        commands.trigger(OrderAt { position });
    }
}

/// `E`: eat something.
fn request_eating(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>) {
    if keys.just_pressed(KeyCode::KeyE) {
        commands.trigger(Eat);
    }
}

/// Harvests the clicked ripe crop, plants on free soil, or walks to the click.
fn order_at(
    order: On<OrderAt>,
    mut commands: Commands,
    config: Res<FarmerConfig>,
    seed: Res<SeedConfig>,
    farmer: Single<(Entity, &Inventory, Has<Busy>), With<Farmer>>,
    sites: PlantingSites,
    recipes: Res<Recipes>,
    ripe: Query<Option<&TargetedBy>, (With<Crop>, With<Ripe>)>,
    harvesters: Query<(), With<Harvester>>,
) {
    let (farmer, inventory, busy) = *farmer;

    if busy {
        info!("The farmer is busy");

        return;
    }

    let mut farmer = commands.entity(farmer);

    farmer.cancel_orders();

    if let Some(crop) = sites.occupant(order.position)
        && let Ok(targeted_by) = ripe.get(crop)
    {
        let claimed = targeted_by.is_some_and(|targeted_by| {
            targeted_by
                .iter()
                .any(|harvester| harvester != farmer.id() && harvesters.contains(harvester))
        });

        if claimed {
            info!("That crop is already being harvested");
        } else {
            farmer.insert(Target(crop));
        }

        return;
    }

    let site = recipes
        .crops
        .get(&seed.crop)
        .and_then(|recipe| sites.at(order.position, recipe.footprint));

    if let Some(site) = site.filter(|site| site.fits && inventory.count(&seed.item) > 0) {
        farmer.insert((
            MoveTo(site.area.0.center()),
            Planting(site.area),
            FieldWork::new(config.action_time),
        ));
    } else {
        farmer.insert(MoveTo(order.position));
    }
}

/// Sends the farmer to remove the clicked crop; anywhere else the order is ignored.
fn remove_at(
    order: On<RemoveAt>,
    mut commands: Commands,
    config: Res<FarmerConfig>,
    farmer: Single<(Entity, Has<Busy>), With<Farmer>>,
    sites: PlantingSites,
    crops: Query<&PlantedArea, With<Crop>>,
) {
    let (farmer, busy) = *farmer;

    if busy {
        info!("The farmer is busy");

        return;
    }

    let Some((crop, area)) = sites
        .occupant(order.position)
        .and_then(|crop| Some((crop, crops.get(crop).ok()?)))
    else {
        info!("There is no crop to remove there");

        return;
    };

    commands.entity(farmer).cancel_orders().insert((
        MoveTo(area.0.center()),
        Removing(crop),
        FieldWork::new(config.action_time),
    ));
}

/// Eats the first edible item of the farmer's inventory and applies its effect.
fn eat(
    _: On<Eat>,
    mut commands: Commands,
    recipes: Res<Recipes>,
    farmer: Single<(Entity, &mut Inventory), With<Farmer>>,
) {
    let (farmer, mut inventory) = farmer.into_inner();
    let edible = inventory.iter().find_map(|(item, _)| {
        let effect = recipes.crops.get(item)?.eat?;

        Some((item.to_owned(), effect))
    });

    let Some((item, effect)) = edible else {
        info!("Nothing to eat");

        return;
    };

    inventory.take(&item);
    effect.apply(&mut commands, farmer, &format!("eat:{item}"));
}

fn busy_while_harvesting(
    harvesting: On<Add<Harvesting>>,
    mut commands: Commands,
    farmers: Query<(), With<Farmer>>,
) {
    if farmers.contains(harvesting.entity) {
        commands.entity(harvesting.entity).insert(Busy);
    }
}

fn free_after_harvesting(
    harvesting: On<Remove<Harvesting>>,
    mut commands: Commands,
    farmers: Query<(), With<Farmer>>,
) {
    if farmers.contains(harvesting.entity) {
        commands.entity(harvesting.entity).try_remove::<Busy>();
    }
}

/// The farmer arrived at its plot: planting or removing starts and the farmer is busy until it ends.
fn start_field_work(
    mut commands: Commands,
    arrived: Query<
        Entity,
        (
            Or<(With<Planting>, With<Removing>)>,
            Without<MoveTo>,
            Without<Busy>,
        ),
    >,
) {
    for farmer in &arrived {
        commands.entity(farmer).insert(Busy);
    }
}

/// Plants only if the ordered area still matches the recipe, still fits, and a seed remains.
fn plant(
    mut commands: Commands,
    mut finished: MessageReader<TimerFinished<FieldWork>>,
    seed: Res<SeedConfig>,
    recipes: Res<Recipes>,
    visuals: Res<RecipeVisuals>,
    mut farmers: Query<(&Planting, &mut Inventory)>,
    sites: PlantingSites,
) {
    for work in finished.read() {
        let Ok((planting, mut inventory)) = farmers.get_mut(work.entity) else {
            continue;
        };

        commands
            .entity(work.entity)
            .remove::<(Planting, FieldWork, Busy)>();

        let site = recipes
            .crops
            .get(&seed.crop)
            .and_then(|recipe| sites.at(planting.0.anchor(), recipe.footprint));

        if !site.is_some_and(|site| site.fits && site.area == planting.0)
            || inventory.count(&seed.item) == 0
        {
            continue;
        }

        if recipes
            .spawn_crop(&mut commands, &visuals, &seed.crop, planting.0)
            .is_some()
        {
            inventory.take(&seed.item);
        }
    }
}

/// Removes the crop the farmer worked on if it is still there, without harvest or seed refund.
fn remove_crop(
    mut commands: Commands,
    mut finished: MessageReader<TimerFinished<FieldWork>>,
    farmers: Query<&Removing>,
    crops: Query<(), With<Crop>>,
) {
    for work in finished.read() {
        let Ok(removing) = farmers.get(work.entity) else {
            continue;
        };

        commands
            .entity(work.entity)
            .remove::<(Removing, FieldWork, Busy)>();

        // Something else, such as an enemy, may have destroyed the crop on the way.
        if crops.contains(removing.0) {
            commands.entity(removing.0).try_despawn();
        }
    }
}

/// Every harvest, by the farmer or anyone else, goes to the farmer's inventory.
fn collect_harvests(
    mut harvested: MessageReader<Harvested>,
    farmer: Single<&mut Inventory, With<Farmer>>,
) {
    let mut inventory = farmer.into_inner();

    for harvest in harvested.read() {
        inventory.add(&harvest.item, harvest.amount);
    }
}

/// A farm shared by the tests of the farmer, rabbits and spells.
#[cfg(test)]
pub mod testing {
    use std::collections::BTreeMap;

    use super::*;
    use crate::beds::Bed;
    use crate::content::effect::StatKind;
    use crate::content::testing::{RecipeApp, crop};
    use crate::content::{CROP_TAG, Effect};
    use crate::game::StartingResources;
    use crate::map::MonsterPath;
    use crate::map::testing::layout;
    use crate::mechanics::flee::FleePlugin;
    use crate::mechanics::growth::GrowthPlugin;
    use crate::mechanics::harvest::HarvestPlugin;
    use crate::mechanics::mana::ManaPlugin;
    use crate::mechanics::movement::MovementPlugin;
    use crate::mechanics::targeting::Targets;
    use crate::rabbits::{RabbitConfig, RabbitsPlugin};
    use crate::spells::{Spell, SpellsConfig, SpellsPlugin};
    use crate::testing::TestApp;

    pub const PLOT_A: Vec2 = Vec2::new(0.0, 0.0);
    pub const PLOT_B: Vec2 = Vec2::new(6.0, 0.0);
    pub const SECOND: Duration = Duration::from_secs(1);
    pub const SEED: &str = "a_seed";
    pub const GROWTH_BOOST: &str = "growth_boost";

    /// The level sections of the farm, before the level starts.
    pub struct Farm {
        pub farmer: FarmerConfig,
        pub rabbits: RabbitConfig,
        pub spells: SpellsConfig,
        pub seeds: u32,
    }

    impl Farm {
        /// A fast farmer, no rabbits and a Growth Boost doubling growth for a minute.
        pub fn new(seeds: u32) -> Self {
            Self {
                farmer: FarmerConfig {
                    speed: 100.0,
                    action_time: SECOND,
                    mana: ManaConfig {
                        max: 10.0,
                        regeneration: 1.0,
                    },
                },
                rabbits: RabbitConfig {
                    count: 0,
                    speed: 2.0,
                    harvest_time: SECOND,
                    flee_radius: 3.0,
                    flee_from: Targets::Only(vec!["enemy".to_owned()]),
                },
                spells: SpellsConfig(BTreeMap::from([(
                    GROWTH_BOOST.to_owned(),
                    Spell {
                        key: 'G',
                        mana_cost: 4.0,
                        cast_time: SECOND,
                        radius: 3.0,
                        targets: Targets::Only(vec![CROP_TAG.to_owned()]),
                        effect: Effect {
                            stat: StatKind::GrowthRate,
                            multiplier: 2.0,
                            duration: Duration::from_secs(60),
                        },
                    },
                )])),
                seeds,
            }
        }

        /// A level with plots at [`PLOT_A`] and [`PLOT_B`], the farmer on [`PLOT_A`] and the
        /// rabbits' home at (0, 8), started.
        pub fn start(self) -> App {
            let mut app = App::level();
            let mut layout = layout();
            layout.beds = [PLOT_A, PLOT_B]
                .map(|center| Bed {
                    origin: (center - Vec2::splat(0.5)).as_dvec2(),
                    columns: 2,
                    rows: 2,
                })
                .into();
            layout.path =
                MonsterPath::try_from(vec![Vec2::new(-9.0, -2.0), Vec2::new(9.0, -2.0)]).unwrap();
            layout.farmer_start = PLOT_A;
            layout.rabbit_home = Vec2::new(0.0, 8.0);

            app.add_plugins((
                MovementPlugin,
                GrowthPlugin,
                HarvestPlugin,
                ManaPlugin,
                FleePlugin,
                FarmerPlugin,
                RabbitsPlugin,
                SpellsPlugin,
            ))
            .with_recipes(Recipes {
                crops: BTreeMap::from([("a".to_owned(), crop(Duration::from_secs(10)))]),
                ..default()
            })
            .init_resource::<CursorGround>()
            .insert_resource(self.farmer)
            .insert_resource(SeedConfig {
                item: SEED.to_owned(),
                crop: "a".to_owned(),
            })
            .insert_resource(self.rabbits)
            .insert_resource(self.spells)
            .insert_resource(layout)
            .insert_resource(DifficultySettings::uniform(StartingResources {
                seeds: self.seeds,
                gold: 0,
            }));

            app.enter(GameState::InLevel);

            app
        }
    }

    /// Test helpers for a farm [`App`].
    pub trait FarmApp {
        fn crops(&mut self) -> Vec<Entity>;

        fn farmer(&mut self) -> Entity;

        /// How many of `item` the farmer holds.
        fn held(&mut self, item: &str) -> u32;

        fn mana(&mut self) -> f32;

        /// Orders the farmer at `position`, as a right click there would.
        fn order_at(&mut self, position: Vec2) -> &mut Self;

        /// Orders the farmer to remove the crop at `position`, as a Shift + right click would.
        fn remove_at(&mut self, position: Vec2) -> &mut Self;
    }

    impl FarmApp for App {
        fn crops(&mut self) -> Vec<Entity> {
            self.world_mut()
                .query_filtered::<Entity, With<Crop>>()
                .iter(self.world())
                .collect()
        }

        fn farmer(&mut self) -> Entity {
            self.world_mut()
                .query_filtered::<Entity, With<Farmer>>()
                .single(self.world())
                .unwrap()
        }

        fn held(&mut self, item: &str) -> u32 {
            let farmer = self.farmer();

            self.world().get::<Inventory>(farmer).unwrap().count(item)
        }

        fn mana(&mut self) -> f32 {
            let farmer = self.farmer();

            self.world().get::<Mana>(farmer).unwrap().current()
        }

        fn order_at(&mut self, position: Vec2) -> &mut Self {
            // Triggering from outside a system leaves the observers' commands queued.
            self.world_mut().trigger(OrderAt { position });
            self.world_mut().flush();

            self
        }

        fn remove_at(&mut self, position: Vec2) -> &mut Self {
            self.world_mut().trigger(RemoveAt { position });
            self.world_mut().flush();

            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{Farm, FarmApp, PLOT_A, PLOT_B, SECOND, SEED};
    use super::*;
    use crate::map::MonsterPath;
    use crate::mechanics::growth::Growth;
    use crate::mechanics::harvest::Harvestable;
    use crate::mechanics::stat::ModifierOf;
    use crate::mechanics::targeting::Tags;
    use crate::testing::{STEP, TestApp};

    #[test]
    fn adjacent_order_snaps_to_the_next_cell_without_spending_up_front() {
        let mut app = Farm::new(2).start();
        app.advance_by(2 * SECOND);
        app.order_at(PLOT_A + Vec2::new(0.7, 0.35));
        assert_eq!(app.held(SEED), 1);
        app.advance_by(2 * SECOND);

        assert_eq!(app.crops().len(), 2);
        assert_eq!(app.held(SEED), 0);
        assert!(app.crops().iter().any(|crop| {
            app.world()
                .get::<Transform>(*crop)
                .unwrap()
                .translation
                .xz()
                == PLOT_A + Vec2::X
        }));
    }

    #[test]
    fn planting_rechecks_the_far_cell_when_work_finishes() {
        let mut app = Farm::new(2).start();
        app.advance_by(2 * SECOND);
        app.world_mut()
            .resource_mut::<Recipes>()
            .crops
            .get_mut("a")
            .unwrap()
            .footprint = UVec2::new(2, 1);
        app.order_at(PLOT_B).advance_by(SECOND / 2);
        let farmer = app.farmer();

        assert!(app.world().get::<Busy>(farmer).is_some());
        app.world_mut().spawn(PlantedArea(Rect::from_center_size(
            PLOT_B + Vec2::X,
            Vec2::ONE,
        )));
        app.advance_by(SECOND);
        assert_eq!(app.crops().len(), 1);
        assert_eq!(app.held(SEED), 1);
        assert!(app.world().get::<Busy>(farmer).is_none());
    }

    #[test]
    fn a_lane_in_the_second_cell_blocks_the_whole_planting_order() {
        let mut app = Farm::new(2).start();
        app.advance_by(2 * SECOND);
        app.world_mut()
            .resource_mut::<Recipes>()
            .crops
            .get_mut("a")
            .unwrap()
            .footprint = UVec2::new(2, 1);
        app.world_mut().resource_mut::<MapLayout>().path =
            MonsterPath::try_from(vec![Vec2::new(7.0, -2.0), Vec2::new(7.0, 3.0)]).unwrap();
        app.order_at(PLOT_B);
        let farmer = app.farmer();

        assert!(app.world().get::<Planting>(farmer).is_none());
        app.advance_by(2 * SECOND);
        assert_eq!(app.held(SEED), 1);
        assert_eq!(app.crops().len(), 1);
    }

    #[test]
    fn a_reloaded_recipe_cannot_change_the_ordered_or_planted_footprint() {
        let mut app = Farm::new(2).start();
        app.advance_by(2 * SECOND);
        app.order_at(PLOT_B).advance_by(SECOND / 2);
        app.world_mut()
            .resource_mut::<Recipes>()
            .crops
            .get_mut("a")
            .unwrap()
            .footprint = UVec2::new(2, 1);
        app.advance_by(SECOND);
        let crops = app.crops();

        assert_eq!(crops.len(), 1);
        assert_eq!(
            app.world().get::<PlantedArea>(crops[0]).unwrap().0.size(),
            Vec2::ONE
        );
        assert_eq!(app.held(SEED), 1);
    }

    #[test]
    fn overhanging_order_is_free_and_a_ripe_multicell_crop_can_be_picked_from_either_cell() {
        let mut app = Farm::new(2).start();
        app.advance_by(2 * SECOND);
        app.world_mut()
            .resource_mut::<Recipes>()
            .crops
            .get_mut("a")
            .unwrap()
            .footprint = UVec2::new(2, 1);

        app.order_at(PLOT_B + Vec2::X).advance_by(2 * SECOND);
        assert_eq!(app.crops().len(), 1);
        assert_eq!(app.held(SEED), 1);
        app.order_at(PLOT_B).advance_by(12 * SECOND);
        assert_eq!(app.crops().len(), 2);
        app.order_at(PLOT_B + Vec2::X).advance_by(2 * SECOND);
        assert_eq!(app.held("a"), 1);
    }

    #[test]
    fn planting_requires_and_consumes_a_seed() {
        let mut app = Farm::new(1).start();

        // The farmer starts the level by planting the first plot.
        app.advance_by(2 * SECOND);
        assert_eq!(app.crops().len(), 1);
        assert_eq!(app.held(SEED), 0);

        app.order_at(PLOT_B).advance_by(2 * SECOND);
        assert_eq!(app.crops().len(), 1);
    }

    #[test]
    fn seeds_are_inventory_items() {
        let mut app = Farm::new(2).start();

        assert_eq!(app.held(SEED), 2);

        let farmer = app.farmer();
        app.world_mut()
            .get_mut::<Inventory>(farmer)
            .unwrap()
            .retain(|item, _| item != SEED);
        app.advance_by(2 * SECOND);

        // Without the seed item nothing is planted.
        assert!(app.crops().is_empty());
    }

    #[test]
    fn planted_crop_comes_from_the_seed_recipe() {
        let mut app = Farm::new(1).start();

        app.advance_by(2 * SECOND);

        let crop = app.crops()[0];
        assert_eq!(
            app.world().get::<Tags>(crop),
            Some(&Tags::new(["crop", "a"]))
        );
    }

    #[test]
    fn harvesting_resets_crop_growth_and_awards_one_yield() {
        let mut app = Farm::new(1).start();

        app.advance_by(12 * SECOND);
        let crop = app.crops()[0];
        assert!(app.world().get::<Growth>(crop).unwrap().is_ripe());

        app.order_at(PLOT_A).advance_by(2 * SECOND);

        let growth = app.world().get::<Growth>(crop).unwrap();
        assert!(!growth.is_ripe());
        assert!(growth.progress() < 0.2);
        assert_eq!(app.held("a"), 1);

        app.order_at(PLOT_A).advance_by(2 * SECOND);
        assert_eq!(app.held("a"), 1);
    }

    #[test]
    fn farmer_does_not_target_a_crop_another_harvester_claimed() {
        let mut app = Farm::new(1).start();

        app.advance_by(12 * SECOND);

        let crop = app.crops()[0];
        assert!(app.world().get::<Ripe>(crop).is_some());

        let other_harvester = app
            .world_mut()
            .spawn((
                Harvester {
                    reach: REACH,
                    duration: SECOND,
                },
                Target(crop),
                Transform::from_translation(PLOT_A.on_ground()),
            ))
            .id();

        app.order_at(PLOT_A);

        let farmer = app.farmer();
        assert!(app.world().get::<Target>(farmer).is_none());
        assert_eq!(
            app.world().get::<Target>(other_harvester),
            Some(&Target(crop))
        );
    }

    #[test]
    fn crop_ripening_this_tick_is_harvested_this_tick() {
        let mut app = Farm::new(0).start();
        let crop = app
            .world_mut()
            .spawn((
                Crop,
                Growth::new(STEP),
                Harvestable {
                    item: "a".to_owned(),
                    amount: 1,
                },
                Transform::from_translation(PLOT_A.on_ground()),
            ))
            .id();
        let farmer = app.farmer();
        app.world_mut().entity_mut(farmer).insert(Target(crop));
        app.world_mut()
            .get_mut::<Harvester>(farmer)
            .unwrap()
            .duration = STEP;

        app.update();

        assert_eq!(app.held("a"), 1);
    }

    #[test]
    fn busy_farmer_refuses_orders_until_the_action_finishes() {
        let mut app = Farm::new(2).start();
        let farmer = app.farmer();

        // Arrived at the first plot and planting.
        app.advance_by(SECOND / 2);
        app.order_at(PLOT_B).update();
        assert!(app.world().get::<Planting>(farmer).is_some());
        assert!(app.world().get::<MoveTo>(farmer).is_none());

        app.advance_by(SECOND);
        app.order_at(PLOT_B);
        assert_eq!(
            app.world().get::<Planting>(farmer),
            Some(&Planting(PlantedArea(Rect::from_center_size(
                PLOT_B,
                Vec2::ONE
            ))))
        );
    }

    #[test]
    fn harvesting_farmer_is_busy() {
        let mut app = Farm::new(1).start();
        let farmer = app.farmer();

        app.advance_by(12 * SECOND);
        app.order_at(PLOT_A).advance_by(SECOND / 2);
        assert!(app.world().get::<Harvesting>(farmer).is_some());
        assert!(app.world().get::<Busy>(farmer).is_some());

        app.order_at(PLOT_B);
        assert!(app.world().get::<MoveTo>(farmer).is_none());

        app.advance_by(SECOND);
        assert!(app.world().get::<Busy>(farmer).is_none());
        assert_eq!(app.held("a"), 1);
    }

    #[test]
    fn walk_order_cancels_a_pending_harvest() {
        let mut farm = Farm::new(1);
        farm.farmer.speed = 1.0;
        let mut app = farm.start();
        let farmer = app.farmer();

        app.advance_by(12 * SECOND);
        // Away from the ripe crop, the farmer is ordered to harvest, then to walk elsewhere.
        let away = PLOT_A + Vec2::new(0.0, 5.0);
        app.world_mut()
            .get_mut::<Transform>(farmer)
            .unwrap()
            .translation = away.on_ground();
        app.order_at(PLOT_A);
        assert!(app.world().get::<Target>(farmer).is_some());

        let crop = app.crops()[0];

        app.order_at(PLOT_A);
        assert_eq!(app.world().get::<Target>(farmer), Some(&Target(crop)));

        app.order_at(away + Vec2::X);
        assert!(app.world().get::<Target>(farmer).is_none());
        assert_eq!(
            app.world().get::<MoveTo>(farmer),
            Some(&MoveTo(away + Vec2::X))
        );
    }

    #[test]
    fn eating_applies_the_recipe_effect_for_its_duration() {
        let mut farm = Farm::new(0);
        farm.farmer.mana.max = 100.0;
        let mut app = farm.start();
        let farmer = app.farmer();
        let full = app.mana();

        app.world_mut()
            .get_mut::<Mana>(farmer)
            .unwrap()
            .try_spend(full);
        app.world_mut()
            .get_mut::<Inventory>(farmer)
            .unwrap()
            .add("a", 1);
        app.world_mut().trigger(Eat);
        app.advance_by(SECOND);
        assert!((app.mana() - 3.0).abs() < 0.1);
        assert_eq!(app.held("a"), 0);

        // The effect lasts five seconds, then regeneration is back to normal.
        app.advance_by(5 * SECOND);
        let before = app.mana();
        app.advance_by(SECOND);
        assert!((app.mana() - before - 1.0).abs() < 0.1);

        // Without anything edible there is nothing to eat.
        app.world_mut()
            .get_mut::<Inventory>(farmer)
            .unwrap()
            .add("inedible", 1);
        app.world_mut().trigger(Eat);
        app.update();
        let effects = app
            .world_mut()
            .query::<&ModifierOf>()
            .iter(app.world())
            .count();
        assert_eq!(effects, 0);
        assert_eq!(app.held("inedible"), 1);
    }

    #[test]
    fn removing_a_ripe_crop_frees_its_cells_without_harvest_or_refund() {
        let mut app = Farm::new(2).start();

        app.advance_by(12 * SECOND);
        let crop = app.crops()[0];
        assert!(app.world().get::<Ripe>(crop).is_some());

        app.remove_at(PLOT_A).advance_by(SECOND / 2);
        let farmer = app.farmer();
        assert!(app.world().get::<Busy>(farmer).is_some());
        assert_eq!(app.crops(), [crop]);

        app.advance_by(SECOND);
        assert!(app.crops().is_empty());
        assert!(app.world().get::<Busy>(farmer).is_none());
        assert_eq!(app.held("a"), 0);
        assert_eq!(app.held(SEED), 1);

        app.order_at(PLOT_A).advance_by(2 * SECOND);
        assert_eq!(app.crops().len(), 1);
        assert_eq!(app.held(SEED), 0);
    }

    #[test]
    fn harvests_by_anyone_go_to_the_farmer() {
        let mut app = Farm::new(0).start();
        let harvester = app.world_mut().spawn_empty().id();

        app.world_mut().write_message(Harvested {
            harvester,
            item: "a".to_owned(),
            amount: 2,
        });
        app.update();

        assert_eq!(app.held("a"), 2);
    }
}
