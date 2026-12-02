//! Content: the enemy, defender and crop variants of the game, as typed recipes.
//!
//! Owns the category markers ([`Enemy`], [`Defender`], [`Crop`]), the [`Recipes`] read from the
//! level file and the [`RecipeVisuals`] built once per recipe. Spawning a recipe copies its values
//! into the behaviour components of the mechanics (movement, targeting, guard, health, melee,
//! growth, harvest) and tags the entity with its category and id, so later recipe changes never
//! alter live entities. [`RecipeStore`] replaces the recipes and rebuilds their visuals together.
//! Agent, crop, visual and effect recipes live in the child modules; each validates itself.

pub mod agent;
pub mod crop;
pub mod effect;
pub mod visual;

use std::collections::BTreeMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::beds::PlantedArea;
pub use crate::content::agent::AgentRecipe;
pub use crate::content::crop::CropRecipe;
pub use crate::content::effect::Effect;

/// Tag shared by every enemy.
pub const ENEMY_TAG: &str = "enemy";
/// Tag shared by every defender.
pub const DEFENDER_TAG: &str = "defender";
/// Tag shared by every crop.
pub const CROP_TAG: &str = "crop";

/// An enemy, spawned from a recipe of the `enemies` section.
#[derive(Component, Debug, Default)]
pub struct Enemy;

/// A defender, spawned from a recipe of the `defenders` section.
#[derive(Component, Debug, Default)]
pub struct Defender;

/// A planted crop, spawned from a recipe of the `crops` section.
#[derive(Component, Debug, Default)]
pub struct Crop;

/// Every content variant, by id.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Recipes {
    pub enemies: BTreeMap<String, AgentRecipe>,
    pub defenders: BTreeMap<String, AgentRecipe>,
    pub crops: BTreeMap<String, CropRecipe>,
}

impl Recipes {
    /// Spawns the enemy `id` at `position`, or nothing if there is no such recipe.
    pub fn spawn_enemy(
        &self,
        commands: &mut Commands,
        visuals: &RecipeVisuals,
        id: &str,
        position: Vec2,
    ) -> Option<Entity> {
        let recipe = self.enemies.get(id)?;

        Some(recipe.spawn(
            commands,
            visuals.enemies.get(id),
            Enemy,
            ENEMY_TAG,
            id,
            position,
        ))
    }

    /// Spawns the defender `id` guarding `position`, or nothing if there is no such recipe.
    pub fn spawn_defender(
        &self,
        commands: &mut Commands,
        visuals: &RecipeVisuals,
        id: &str,
        position: Vec2,
    ) -> Option<Entity> {
        let recipe = self.defenders.get(id)?;

        Some(recipe.spawn(
            commands,
            visuals.defenders.get(id),
            Defender,
            DEFENDER_TAG,
            id,
            position,
        ))
    }

    /// Plants the crop `id` in `area`, or nothing if there is no such recipe.
    pub fn spawn_crop(
        &self,
        commands: &mut Commands,
        visuals: &RecipeVisuals,
        id: &str,
        area: PlantedArea,
    ) -> Option<Entity> {
        let recipe = self.crops.get(id)?;

        Some(recipe.spawn(commands, visuals.crops.get(id), id, area))
    }
}

/// The mesh and material shared by every agent of a recipe.
#[derive(Debug)]
struct Look {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

/// The mesh and materials shared by every crop of a recipe.
#[derive(Debug)]
struct CropLook {
    mesh: Handle<Mesh>,
    growing: Handle<StandardMaterial>,
    ripe: Handle<StandardMaterial>,
}

/// Meshes and materials of every recipe, shared by all entities spawned from it.
#[derive(Resource, Debug, Default)]
pub struct RecipeVisuals {
    enemies: BTreeMap<String, Look>,
    defenders: BTreeMap<String, Look>,
    crops: BTreeMap<String, CropLook>,
}

impl RecipeVisuals {
    /// Builds one mesh and material set per recipe.
    pub fn build(
        recipes: &Recipes,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> Self {
        let mut agent_looks = |agents: &BTreeMap<String, AgentRecipe>| {
            agents
                .iter()
                .map(|(id, recipe)| {
                    let look = Look {
                        mesh: meshes.add(recipe.visual.shape.mesh()),
                        material: materials.add(Color::from(recipe.visual.color)),
                    };

                    (id.clone(), look)
                })
                .collect::<BTreeMap<_, _>>()
        };
        let enemies = agent_looks(&recipes.enemies);
        let defenders = agent_looks(&recipes.defenders);
        let crops = recipes
            .crops
            .iter()
            .map(|(id, recipe)| {
                let look = CropLook {
                    mesh: meshes.add(recipe.visual.shape.mesh()),
                    growing: materials.add(Color::from(recipe.visual.color)),
                    ripe: materials.add(Color::from(recipe.visual.ripe_color)),
                };

                (id.clone(), look)
            })
            .collect();

        Self {
            enemies,
            defenders,
            crops,
        }
    }
}

/// Access to the recipes that keeps their visuals in step with them.
#[derive(SystemParam)]
pub struct RecipeStore<'w> {
    recipes: ResMut<'w, Recipes>,
    visuals: ResMut<'w, RecipeVisuals>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
}

impl RecipeStore<'_> {
    /// The current recipes.
    pub fn recipes(&self) -> &Recipes {
        &self.recipes
    }

    /// Replaces the recipes and rebuilds their visuals. Live entities keep their values.
    pub fn replace(&mut self, recipes: Recipes) {
        *self.visuals = RecipeVisuals::build(&recipes, &mut self.meshes, &mut self.materials);
        *self.recipes = recipes;
    }
}

/// Holds the recipes and their visuals.
pub struct ContentPlugin;

impl Plugin for ContentPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Recipes>()
            .init_resource::<RecipeVisuals>();
    }
}

/// Recipes shared by tests of the plugins that spawn content.
#[cfg(test)]
pub mod testing {
    use std::time::Duration;

    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::content::agent::{MeleeRecipe, Roaming};
    use crate::content::effect::StatKind;
    use crate::content::visual::{CropVisual, Rgb, Shape, Visual};
    use crate::mechanics::targeting::Targets;

    /// A plain sphere.
    pub fn visual() -> Visual {
        Visual {
            shape: Shape::Sphere { radius: 0.3 },
            color: Rgb(1.0, 1.0, 1.0),
        }
    }

    /// An enemy walking the path at `speed`, attacking `targets` within `sight`.
    pub fn enemy(targets: &[&str], speed: f32, sight: f32) -> AgentRecipe {
        AgentRecipe {
            health: 3.0,
            speed,
            sight,
            targets: Targets::Only(targets.iter().map(|tag| (*tag).to_owned()).collect()),
            movement: Roaming::FollowPath,
            pursue: Some(0.65),
            melee: Some(MeleeRecipe {
                damage: 1.0,
                range: 0.65,
                interval: Duration::from_secs(1),
            }),
            visual: visual(),
        }
    }

    /// A guard with an area of `radius` that attacks enemies.
    pub fn defender(radius: f32) -> AgentRecipe {
        AgentRecipe {
            health: 10.0,
            speed: 4.0,
            sight: radius,
            targets: Targets::Only(vec![ENEMY_TAG.to_owned()]),
            movement: Roaming::Guard,
            pursue: Some(0.7),
            melee: Some(MeleeRecipe {
                damage: 1.0,
                range: 0.7,
                interval: Duration::from_millis(500),
            }),
            visual: visual(),
        }
    }

    /// An edible crop that ripens after `growth_time`.
    pub fn crop(growth_time: Duration) -> CropRecipe {
        CropRecipe {
            footprint: UVec2::ONE,
            health: 3.0,
            growth_time,
            harvest_yield: 1,
            eat: Some(Effect {
                stat: StatKind::ManaRegeneration,
                multiplier: 3.0,
                duration: Duration::from_secs(5),
            }),
            visual: CropVisual {
                shape: Shape::Sphere { radius: 0.3 },
                color: Rgb(0.0, 1.0, 0.0),
                ripe_color: Rgb(1.0, 0.0, 0.0),
            },
        }
    }

    /// Test helpers for recipes in an [`App`].
    pub trait RecipeApp {
        /// Adds the content plugin with these recipes and their visuals.
        fn with_recipes(&mut self, recipes: Recipes) -> &mut Self;

        /// Spawns the enemy `id` at `position` and applies the commands.
        fn spawn_enemy(&mut self, id: &'static str, position: Vec2) -> Entity;
    }

    impl RecipeApp for App {
        fn with_recipes(&mut self, recipes: Recipes) -> &mut Self {
            if !self.is_plugin_added::<ContentPlugin>() {
                self.add_plugins(ContentPlugin);
            }

            self.world_mut()
                .run_system_once(move |mut store: RecipeStore| store.replace(recipes.clone()))
                .expect("recipes can be stored");

            self
        }

        fn spawn_enemy(&mut self, id: &'static str, position: Vec2) -> Entity {
            self.world_mut()
                .run_system_once(
                    move |mut commands: Commands,
                          recipes: Res<Recipes>,
                          visuals: Res<RecipeVisuals>| {
                        recipes.spawn_enemy(&mut commands, &visuals, id, position)
                    },
                )
                .expect("the spawn system runs")
                .expect("the enemy recipe exists")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{RecipeApp, enemy};
    use super::*;
    use crate::mechanics::health::Health;
    use crate::mechanics::movement::{FollowPath, MoveSpeed, Pursue};
    use crate::mechanics::stat::Stat;
    use crate::mechanics::targeting::{Sight, Tags};
    use crate::testing::TestApp;

    fn recipes() -> Recipes {
        Recipes {
            enemies: BTreeMap::from([("a".to_owned(), enemy(&["b"], 2.0, 3.0))]),
            ..default()
        }
    }

    #[test]
    fn spawned_enemy_has_category_and_id_tags() {
        let mut app = App::level();
        app.with_recipes(recipes());

        let enemy = app.spawn_enemy("a", Vec2::new(1.0, 2.0));

        let world = app.world();
        assert_eq!(world.get::<Tags>(enemy), Some(&Tags::new([ENEMY_TAG, "a"])));
        assert!(world.get::<Enemy>(enemy).is_some());
        assert_eq!(world.get::<Stat<MoveSpeed>>(enemy).unwrap().value(), 2.0);
        assert_eq!(world.get::<Pursue>(enemy), Some(&Pursue { distance: 0.65 }));
        assert_eq!(world.get::<Sight>(enemy).unwrap().radius, 3.0);
        assert!(world.get::<FollowPath>(enemy).is_some());
        assert!(world.get::<Mesh3d>(enemy).is_some());
        assert_eq!(
            world.get::<Transform>(enemy).unwrap().translation.xz(),
            Vec2::new(1.0, 2.0)
        );
    }

    #[test]
    fn reload_keeps_live_stats() {
        let mut app = App::level();
        app.with_recipes(recipes());
        let veteran = app.spawn_enemy("a", Vec2::ZERO);

        let mut stronger = recipes();
        stronger.enemies.get_mut("a").unwrap().health = 10.0;
        app.with_recipes(stronger);
        let recruit = app.spawn_enemy("a", Vec2::ZERO);

        assert_eq!(app.world().get::<Health>(veteran).unwrap().max(), 3.0);
        assert_eq!(app.world().get::<Health>(recruit).unwrap().max(), 10.0);
    }

    #[test]
    fn unknown_recipe_spawns_nothing() {
        let mut commands_world = World::new();
        let mut commands = commands_world.commands();

        assert!(
            recipes()
                .spawn_enemy(
                    &mut commands,
                    &RecipeVisuals::default(),
                    "missing",
                    Vec2::ZERO
                )
                .is_none()
        );
    }
}
