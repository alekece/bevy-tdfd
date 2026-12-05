//! The level asset: loading, validation and hot reload.
//!
//! Loads the level definition from a RON asset and validates it: a bad value fails the load with a
//! [`LevelError`] naming its field (see [`validate`]). The content recipes go to [`RecipeStore`];
//! every other section is copied into the resource of the plugin that uses it when a level starts,
//! so editing the file while the game runs (hot reload) changes the next level, not the running one.
//! Recipes update right away for future spawns, unless the running level still uses a recipe the
//! new file removes: then they wait for the next level.

pub mod validate;

use std::collections::BTreeMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_common_assets::ron::RonAssetPlugin;
use serde::Deserialize;

use crate::content::{AgentRecipe, CropRecipe, RecipeStore, Recipes};
use crate::farmer::{FarmerConfig, SeedConfig};
use crate::game::{DifficultySettings, GameState, Timeline};
use crate::level::validate::{LevelError, Validate};
use crate::map::{MapLayout, PeddlerTrade};
use crate::mechanics::trade::Trade;
use crate::peddler::PeddlerConfig;
use crate::rabbits::RabbitConfig;
use crate::spells::SpellsConfig;
use crate::waves::WaveScript;

const LEVEL_PATH: &str = "data/levels/prototype.level.ron";

/// Everything a level is made of, as authored in `assets/data/levels/*.level.ron`.
#[derive(Asset, TypePath, Debug, Clone, Deserialize)]
#[serde(try_from = "UnvalidatedLevelDefinition")]
pub struct LevelDefinition {
    pub difficulties: DifficultySettings,
    pub timeline: Timeline,
    pub map: MapLayout,
    pub farmer: FarmerConfig,
    pub seed: SeedConfig,
    pub rabbits: RabbitConfig,
    pub spells: SpellsConfig,
    pub peddler: PeddlerConfig,
    /// What the peddler buys and sells.
    pub trade: Trade,
    pub waves: WaveScript,
    pub recipes: Recipes,
}

impl LevelDefinition {
    /// The first recipe the running level uses (its waves, seed or shop) that `recipes` lacks.
    fn missing_recipe(
        recipes: &Recipes,
        waves: &WaveScript,
        seed: &SeedConfig,
        trade: &Trade,
    ) -> Option<String> {
        let enemies = waves
            .waves()
            .iter()
            .map(|wave| &wave.enemy)
            .find(|id| !recipes.enemies.contains_key(*id));
        let crops = std::iter::once(&seed.crop)
            .chain(trade.buys.keys())
            .find(|id| !recipes.crops.contains_key(*id));
        let defenders = trade
            .sells
            .keys()
            .find(|id| !recipes.defenders.contains_key(*id));

        enemies.or(crops).or(defenders).cloned()
    }

    /// Copies every section but the recipes into the resources of the plugins that use them.
    fn insert_sections(&self, commands: &mut Commands) {
        commands.insert_resource(self.difficulties.clone());
        commands.insert_resource(self.timeline.clone());
        commands.insert_resource(self.map.clone());
        commands.insert_resource(self.farmer.clone());
        commands.insert_resource(self.seed.clone());
        commands.insert_resource(self.rabbits.clone());
        commands.insert_resource(self.spells.clone());
        commands.insert_resource(self.peddler.clone());
        commands.insert_resource(PeddlerTrade(self.trade.clone()));
        commands.insert_resource(self.waves.clone());
    }

    fn validate(&self) -> Result<(), LevelError> {
        self.map.validate("map")?;
        self.farmer.validate("farmer")?;
        self.rabbits.validate("rabbits")?;
        self.spells.validate("spells")?;
        self.peddler.validate("peddler")?;

        for (section, agents) in [
            ("enemies", &self.recipes.enemies),
            ("defenders", &self.recipes.defenders),
        ] {
            for (id, recipe) in agents {
                recipe.validate(&format!("{section}.{id}"))?;
            }
        }

        for (id, recipe) in &self.recipes.crops {
            recipe.validate(&format!("crops.{id}"))?;
        }

        for (index, wave) in self.waves.waves().iter().enumerate() {
            LevelError::require_recipe(
                &self.recipes.enemies,
                format!("waves[{index}].enemy"),
                &wave.enemy,
                "enemies",
            )?;
        }

        LevelError::require_recipe(
            &self.recipes.crops,
            "seed.crop".to_owned(),
            &self.seed.crop,
            "crops",
        )?;

        let footprint = self.recipes.crops[&self.seed.crop].footprint;

        if self.map.opening_site(footprint).is_none() {
            return Err(LevelError::NoOpeningSite);
        }

        for id in self.trade.buys.keys() {
            LevelError::require_recipe(&self.recipes.crops, "trade.buys".to_owned(), id, "crops")?;
        }

        for id in self.trade.sells.keys() {
            LevelError::require_recipe(
                &self.recipes.defenders,
                "trade.sells".to_owned(),
                id,
                "defenders",
            )?;
        }

        if self.trade.sells.is_empty() {
            return Err(LevelError::NothingForSale);
        }

        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UnvalidatedLevelDefinition {
    difficulties: DifficultySettings,
    timeline: Timeline,
    map: MapLayout,
    farmer: FarmerConfig,
    seed: SeedConfig,
    rabbits: RabbitConfig,
    spells: SpellsConfig,
    peddler: PeddlerConfig,
    trade: Trade,
    waves: WaveScript,
    enemies: BTreeMap<String, AgentRecipe>,
    defenders: BTreeMap<String, AgentRecipe>,
    crops: BTreeMap<String, CropRecipe>,
}

impl TryFrom<UnvalidatedLevelDefinition> for LevelDefinition {
    type Error = LevelError;

    fn try_from(level: UnvalidatedLevelDefinition) -> Result<Self, Self::Error> {
        let level = Self {
            difficulties: level.difficulties,
            timeline: level.timeline,
            map: level.map,
            farmer: level.farmer,
            seed: level.seed,
            rabbits: level.rabbits,
            spells: level.spells,
            peddler: level.peddler,
            trade: level.trade,
            waves: level.waves,
            recipes: Recipes {
                enemies: level.enemies,
                defenders: level.defenders,
                crops: level.crops,
            },
        };

        level.validate()?;

        Ok(level)
    }
}

/// The level definition being played.
#[derive(Resource, Debug)]
struct CurrentLevel(Handle<LevelDefinition>);

/// The sections of the running level that name recipes.
#[derive(SystemParam)]
struct RunningLevel<'w> {
    waves: Option<Res<'w, WaveScript>>,
    seed: Option<Res<'w, SeedConfig>>,
    trade: Option<Res<'w, PeddlerTrade>>,
}

impl RunningLevel<'_> {
    /// The first recipe the running level uses that `recipes` lacks.
    fn missing_recipe(&self, recipes: &Recipes) -> Option<String> {
        let (Some(waves), Some(seed), Some(trade)) = (&self.waves, &self.seed, &self.trade) else {
            return None;
        };

        LevelDefinition::missing_recipe(recipes, waves, seed, &trade.0)
    }
}

/// Loads the level definition, applies it when a level starts and hot reloads its recipes.
pub struct LevelPlugin;

impl Plugin for LevelPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(RonAssetPlugin::<LevelDefinition>::new(&["level.ron"]))
            .add_systems(Startup, load_level)
            .add_systems(Update, apply_reloaded_level)
            // Copying on exit makes the sections visible to every `OnEnter(InLevel)` system.
            .add_systems(OnExit(GameState::Menu), apply_level)
            .add_systems(OnExit(GameState::Results), apply_level)
            .add_systems(OnExit(GameState::Restarting), apply_level);
    }
}

fn load_level(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.insert_resource(CurrentLevel(asset_server.load(LEVEL_PATH)));
}

/// Copies every section of the current level into resources and replaces the recipes.
fn apply_level(
    mut commands: Commands,
    current_level: Res<CurrentLevel>,
    levels: Res<Assets<LevelDefinition>>,
    mut store: RecipeStore,
) {
    let Some(level) = levels.get(&current_level.0) else {
        return;
    };

    level.insert_sections(&mut commands);
    store.replace(level.recipes.clone());
}

/// Applies the level on first load and the recipes of every valid hot reload.
fn apply_reloaded_level(
    mut commands: Commands,
    mut asset_events: MessageReader<AssetEvent<LevelDefinition>>,
    current_level: Res<CurrentLevel>,
    levels: Res<Assets<LevelDefinition>>,
    state: Res<State<GameState>>,
    mut next_state: ResMut<NextState<GameState>>,
    running: RunningLevel,
    mut store: RecipeStore,
) {
    let reloaded = asset_events.read().any(|event| match event {
        AssetEvent::Added { id }
        | AssetEvent::LoadedWithDependencies { id }
        | AssetEvent::Modified { id } => *id == current_level.0.id(),
        _ => false,
    });

    if !reloaded {
        return;
    }

    let Some(level) = levels.get(&current_level.0) else {
        return;
    };

    match state.get() {
        GameState::Loading => {
            level.insert_sections(&mut commands);
            next_state.set(GameState::Menu);
        }
        GameState::InLevel => {
            if let Some(id) = running.missing_recipe(&level.recipes) {
                warn!(
                    "The running level still uses recipe {id:?}; new recipes apply when the next \
                     level starts"
                );

                return;
            }
        }
        GameState::Menu | GameState::Restarting | GameState::Results => {}
    }

    if store.recipes() != &level.recipes {
        store.replace(level.recipes.clone());
    }

    info!("Level definition applied");
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::math::DVec2;

    use super::*;
    use crate::beds::Bed;
    use crate::content::ContentPlugin;
    use crate::content::agent::Roaming;
    use crate::content::testing::{crop, defender, enemy};
    use crate::farmer::testing::{Farm, GROWTH_BOOST, SEED};
    use crate::game::{Difficulty, StartingResources};
    use crate::map::{MapPlugin, testing::layout};
    use crate::stage::FIELD_HALF_SIZE;
    use crate::testing::TestApp;
    use crate::waves::{Wave, WavesPlugin};

    const PROTOTYPE_LEVEL: &str = include_str!("../assets/data/levels/prototype.level.ron");

    fn parse(source: &str) -> ron::error::SpannedResult<LevelDefinition> {
        ron::from_str(source)
    }

    fn valid_level() -> LevelDefinition {
        let farm = Farm::new(1);
        let mut map = layout();
        map.beds.push(Bed {
            origin: DVec2::new(0.0, 3.0),
            columns: 2,
            rows: 2,
        });

        LevelDefinition {
            difficulties: DifficultySettings::uniform(StartingResources {
                seeds: farm.seeds,
                gold: 1,
            }),
            timeline: Timeline {
                length: Duration::from_secs(30),
                sell_window: Duration::from_secs(5),
            },
            map,
            farmer: farm.farmer,
            seed: SeedConfig {
                item: SEED.to_owned(),
                crop: "crop".to_owned(),
            },
            rabbits: farm.rabbits,
            spells: farm.spells,
            peddler: PeddlerConfig {
                trip_duration: Duration::from_secs(1),
            },
            trade: Trade {
                sells: [("guard".to_owned(), 1)].into(),
                ..default()
            },
            waves: WaveScript::from(vec![Wave {
                at: Duration::from_secs(1),
                enemy: "ant".to_owned(),
                count: 1,
            }]),
            recipes: Recipes {
                enemies: [("ant".to_owned(), enemy(&["crystal"], 1.0, 2.0))].into(),
                defenders: [("guard".to_owned(), defender(2.0))].into(),
                crops: [("crop".to_owned(), crop(Duration::from_secs(1)))].into(),
            },
        }
    }

    #[test]
    fn zero_trip_duration_is_a_field_specific_parse_error() {
        let (before, duration) = PROTOTYPE_LEVEL
            .split_once("trip_duration:")
            .expect("the prototype has a peddler trip duration");
        let (duration, after) = duration
            .trim_start()
            .strip_prefix('"')
            .and_then(|quoted| quoted.split_once('"'))
            .expect("the trip duration is a RON string");

        assert_ne!(duration, "0s", "the fixture must change the duration");
        let invalid = format!(r#"{before}trip_duration: "0s"{after}"#);
        let error = parse(&invalid).unwrap_err();

        assert_eq!(
            error.code,
            ron::Error::Message("peddler.trip_duration must be greater than zero".to_owned())
        );
    }

    #[test]
    fn prototype_level_parses_and_references_resolve() {
        let level = parse(PROTOTYPE_LEVEL).unwrap();

        assert!(level.map.path.waypoints().len() >= 2);
        assert!(
            level
                .map
                .beds
                .iter()
                .all(|bed| bed.rows > 1 && bed.columns > 1)
        );
        assert!(level.timeline.sell_window < level.timeline.length);
        assert!(!level.waves.waves().is_empty());
        assert!(!level.trade.sells.is_empty());
        assert_eq!(
            LevelDefinition::missing_recipe(
                &level.recipes,
                &level.waves,
                &level.seed,
                &level.trade
            ),
            None
        );

        for difficulty in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
            assert!(level.difficulties.starting_resources(difficulty).seeds >= 1);
        }
    }

    #[test]
    fn hard_difficulty_can_afford_a_defender_at_level_start() {
        let level = parse(PROTOTYPE_LEVEL).unwrap();
        let hard = level.difficulties.starting_resources(Difficulty::Hard);
        let cheapest = level.trade.sells.values().min().unwrap();

        assert!(hard.seeds >= 1);
        assert!(hard.gold >= *cheapest);
    }

    #[test]
    fn prototype_beds_are_in_sight_of_path_followers() {
        let level = parse(PROTOTYPE_LEVEL).unwrap();
        let followers = level
            .recipes
            .enemies
            .values()
            .filter(|recipe| recipe.movement == Roaming::FollowPath);

        for follower in followers {
            assert!(
                level
                    .map
                    .beds
                    .iter()
                    .all(|bed| level.map.path.distance_to(bed.bounds().center()) <= follower.sight)
            );
        }
    }

    #[test]
    fn malformed_level_is_a_parse_error() {
        assert!(parse("(difficulties: (easy: (seeds: 1").is_err());
    }

    #[test]
    fn bed_validation_identifies_the_invalid_bed() {
        let mut level = valid_level();
        level.map.beds.push(Bed {
            origin: DVec2::new(3.0, 3.0),
            columns: 2,
            rows: 0,
        });
        assert_eq!(
            level.validate(),
            Err(LevelError::NotPositive {
                field: "map.beds[1].rows".to_owned(),
            })
        );

        level.map.beds[1] = level.map.beds[0].clone();
        assert_eq!(
            level.validate(),
            Err(LevelError::OverlappingBeds {
                field: "map.beds[1]".to_owned(),
            })
        );

        level.map.beds[1].origin.x = f64::from(FIELD_HALF_SIZE);
        assert_eq!(
            level.validate(),
            Err(LevelError::OutsideField {
                field: "map.beds[1]".to_owned(),
            })
        );
    }

    #[test]
    fn seed_footprint_must_be_positive_and_fit_the_opening_site() {
        let mut level = valid_level();

        level.validate().unwrap();
        level.recipes.crops.get_mut("crop").unwrap().footprint = UVec2::new(1, 0);
        assert_eq!(
            level.validate(),
            Err(LevelError::NotPositive {
                field: "crops.crop.footprint".to_owned(),
            })
        );

        let columns = u32::from(level.map.beds[0].columns);
        level.recipes.crops.get_mut("crop").unwrap().footprint = UVec2::new(columns + 1, 1);
        assert_eq!(level.validate(), Err(LevelError::NoOpeningSite));
    }

    #[test]
    fn zero_enemy_health_names_the_field() {
        let mut level = valid_level();
        level.recipes.enemies.get_mut("ant").unwrap().health = 0.0;

        assert_eq!(
            level.validate(),
            Err(LevelError::NotPositive {
                field: "enemies.ant.health".to_owned(),
            })
        );
    }

    #[test]
    fn unknown_wave_enemy_names_the_field() {
        let mut level = valid_level();
        level.recipes.enemies.clear();

        assert_eq!(
            level.validate(),
            Err(LevelError::UnknownRecipe {
                field: "waves[0].enemy".to_owned(),
                id: "ant".to_owned(),
                section: "enemies",
            })
        );
    }

    #[test]
    fn unknown_seed_crop_names_the_field() {
        let mut level = valid_level();
        level.seed.crop = "missing".to_owned();

        assert_eq!(
            level.validate(),
            Err(LevelError::UnknownRecipe {
                field: "seed.crop".to_owned(),
                id: "missing".to_owned(),
                section: "crops",
            })
        );
    }

    #[test]
    fn nothing_for_sale_is_rejected() {
        let mut level = valid_level();
        level.trade.sells.clear();

        assert_eq!(level.validate(), Err(LevelError::NothingForSale));
    }

    #[test]
    fn bad_effect_multiplier_is_rejected() {
        let mut level = valid_level();

        for multiplier in [-1.0, 0.0, f32::NAN, f32::INFINITY, 1000.0] {
            level
                .spells
                .0
                .get_mut(GROWTH_BOOST)
                .unwrap()
                .effect
                .multiplier = multiplier;
            let error = level.validate().unwrap_err().to_string();

            assert!(
                error.contains("spells.growth_boost.effect.multiplier"),
                "{multiplier} should be rejected as a multiplier, got {error}"
            );
        }
    }

    #[test]
    fn spell_key_must_be_a_letter() {
        let mut level = valid_level();
        level.spells.0.get_mut(GROWTH_BOOST).unwrap().key = '1';

        assert_eq!(
            level.validate(),
            Err(LevelError::NotALetterKey {
                field: "spells.growth_boost.key".to_owned(),
                key: '1',
            })
        );
    }

    #[test]
    fn spell_keys_must_be_free() {
        let mut level = valid_level();
        let spell = level.spells.0.get_mut(GROWTH_BOOST).unwrap();
        spell.key = 'e';

        assert_eq!(
            level.validate(),
            Err(LevelError::KeyTaken {
                field: "spells.growth_boost.key".to_owned(),
                key: 'e',
                used_by: "the game".to_owned(),
            })
        );

        let spell = level.spells.0.get_mut(GROWTH_BOOST).unwrap();
        spell.key = 'G';
        let duplicate = spell.clone();
        level.spells.0.insert("another".to_owned(), duplicate);
        assert_eq!(
            level.validate(),
            Err(LevelError::KeyTaken {
                field: "spells.growth_boost.key".to_owned(),
                key: 'G',
                used_by: "spells.another".to_owned(),
            })
        );
    }

    #[test]
    fn pursue_distance_must_be_within_melee_range_and_nonnegative() {
        let mut level = valid_level();
        let enemy = level.recipes.enemies.get_mut("ant").unwrap();
        let range = enemy.melee.as_ref().unwrap().range;
        enemy.pursue = Some(range + 1.0);

        assert_eq!(
            level.validate(),
            Err(LevelError::TooLarge {
                field: "enemies.ant.pursue".to_owned(),
                max: range,
            })
        );

        level.recipes.enemies.get_mut("ant").unwrap().pursue = Some(-1.0);
        assert_eq!(
            level.validate(),
            Err(LevelError::Negative {
                field: "enemies.ant.pursue".to_owned(),
            })
        );
    }

    #[test]
    fn negative_mana_values_are_rejected_and_zero_is_allowed() {
        let mut level = valid_level();
        level.farmer.mana.regeneration = -1.0;

        assert_eq!(
            level.validate(),
            Err(LevelError::Negative {
                field: "farmer.mana.regeneration".to_owned(),
            })
        );

        level.farmer.mana.regeneration = 0.0;
        level.spells.0.get_mut(GROWTH_BOOST).unwrap().mana_cost = -1.0;

        assert_eq!(
            level.validate(),
            Err(LevelError::Negative {
                field: "spells.growth_boost.mana_cost".to_owned(),
            })
        );

        level.spells.0.get_mut(GROWTH_BOOST).unwrap().mana_cost = 0.0;
        level.validate().unwrap();
    }

    #[test]
    fn nonpositive_crystal_health_is_a_field_specific_error() {
        let mut level = valid_level();
        level.map.crystal_health = 0.0;

        assert_eq!(
            level.validate(),
            Err(LevelError::NotPositive {
                field: "map.crystal_health".to_owned(),
            })
        );
    }

    fn level_app() -> (App, Handle<LevelDefinition>) {
        let mut app = App::level();
        app.add_plugins((LevelPlugin, MapPlugin, ContentPlugin, WavesPlugin));

        let level = app
            .world_mut()
            .resource_mut::<Assets<LevelDefinition>>()
            .add(parse(PROTOTYPE_LEVEL).unwrap());
        app.insert_resource(CurrentLevel(level.clone()));
        // Frame 1 emits the asset event, frame 2 reads it and requests Menu, frame 3 enters Menu.
        app.update();
        app.update();
        app.update();

        (app, level)
    }

    fn reload(
        app: &mut App,
        handle: &Handle<LevelDefinition>,
        edit: impl FnOnce(&mut LevelDefinition),
    ) {
        let mut assets = app.world_mut().resource_mut::<Assets<LevelDefinition>>();
        let mut level = assets.get(handle).unwrap().clone();
        edit(&mut level);
        assets.insert(handle.id(), level).unwrap();
        // The modified event is emitted at the end of one frame and read in the next.
        app.update();
        app.update();
    }

    fn rename_green_ant(level: &mut LevelDefinition) {
        let recipe = level.recipes.enemies.remove("green_ant").unwrap();
        level.recipes.enemies.insert("black_ant".to_owned(), recipe);
        level.waves = WaveScript::from(
            level
                .waves
                .waves()
                .iter()
                .cloned()
                .map(|mut wave| {
                    wave.enemy = "black_ant".to_owned();
                    wave
                })
                .collect::<Vec<_>>(),
        );
    }

    #[test]
    fn first_load_applies_the_level_and_opens_the_menu() {
        let (app, _) = level_app();

        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Menu
        );
        assert!(
            app.world()
                .resource::<Recipes>()
                .enemies
                .contains_key("green_ant")
        );
        assert!(app.world().contains_resource::<FarmerConfig>());
    }

    #[test]
    fn mid_level_rename_is_deferred() {
        let (mut app, handle) = level_app();
        app.enter(GameState::InLevel);

        reload(&mut app, &handle, rename_green_ant);

        let recipes = app.world().resource::<Recipes>();
        assert!(recipes.enemies.contains_key("green_ant"));
        assert!(!recipes.enemies.contains_key("black_ant"));

        app.enter(GameState::Results).enter(GameState::InLevel);

        let recipes = app.world().resource::<Recipes>();
        assert!(recipes.enemies.contains_key("black_ant"));
        assert_eq!(
            app.world().resource::<WaveScript>().waves()[0].enemy,
            "black_ant"
        );
    }

    #[test]
    fn mid_level_stat_change_applies_to_recipes_only() {
        let (mut app, handle) = level_app();
        app.enter(GameState::InLevel);

        reload(&mut app, &handle, |level| {
            level.recipes.enemies.get_mut("green_ant").unwrap().health = 7.0;
            level.map.crystal_health = 50.0;
        });

        assert_eq!(
            app.world().resource::<Recipes>().enemies["green_ant"].health,
            7.0
        );
        assert_eq!(app.world().resource::<MapLayout>().crystal_health, 100.0);
    }
}
