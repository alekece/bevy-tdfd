//! Farmer rabbits: helpers that harvest ripe crops on their own and run from danger.
//!
//! Owns the [`RabbitConfig`] section of the level and the [`FarmerRabbit`] marker. Rabbits are only
//! composition, with no system of their own: harvest picks their ripe crop ([`AutoHarvest`]),
//! movement walks them to it ([`Pursue`]) and back [`Home`], and flee makes them run from what their
//! [`Flee`] names. What they harvest goes to the farmer's inventory (see the farmer plugin).

use std::time::Duration;

use bevy::prelude::*;
use serde::Deserialize;

use crate::game::GameState;
use crate::level::validate::{LevelError, LevelValue, Validate};
use crate::map::MapLayout;
use crate::mechanics::flee::Flee;
use crate::mechanics::harvest::{AutoHarvest, Harvester};
use crate::mechanics::movement::{GroundPosition, Home, MoveSpeed, Pursue};
use crate::mechanics::stat::Stat;
use crate::mechanics::targeting::Targets;

/// How close a rabbit gets to a crop to harvest it, in world units.
const REACH: f32 = 0.6;
/// Distance between rabbits at their home, in world units.
const RABBIT_SPACING: f32 = 0.8;
const RABBIT_COLOR: Color = Color::srgb(0.95, 0.95, 0.9);

/// Farmer rabbit values of a level.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RabbitConfig {
    pub count: u32,
    /// Walking speed, in world units per second.
    pub speed: f32,
    #[serde(with = "humantime_serde")]
    pub harvest_time: Duration,
    /// Rabbits run from what they flee closer than this, in world units.
    pub flee_radius: f32,
    /// What rabbits run from.
    pub flee_from: Targets,
}

impl Validate for RabbitConfig {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.speed.positive(&format!("{field}.speed"))?;
        self.harvest_time
            .positive(&format!("{field}.harvest_time"))?;
        self.flee_radius.positive(&format!("{field}.flee_radius"))
    }
}

/// A farmer rabbit.
#[derive(Component, Debug)]
pub struct FarmerRabbit;

/// The mesh and material shared by every rabbit.
#[derive(Resource, Debug)]
struct RabbitAssets {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

impl FromWorld for RabbitAssets {
    fn from_world(world: &mut World) -> Self {
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Capsule3d::new(0.18, 0.3));

        Self {
            mesh,
            material: world
                .resource_mut::<Assets<StandardMaterial>>()
                .add(RABBIT_COLOR),
        }
    }
}

/// Spawns the farmer rabbits when a level starts.
pub struct RabbitsPlugin;

impl Plugin for RabbitsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RabbitAssets>()
            .add_systems(OnEnter(GameState::InLevel), spawn_rabbits);
    }
}

fn spawn_rabbits(
    mut commands: Commands,
    config: Res<RabbitConfig>,
    layout: Res<MapLayout>,
    assets: Res<RabbitAssets>,
) {
    for index in 0..config.count {
        let home = layout.rabbit_home + Vec2::X * (index as f32 * RABBIT_SPACING);

        commands.spawn((
            Name::new("Farmer rabbit"),
            FarmerRabbit,
            Home(home),
            Stat::<MoveSpeed>::new(config.speed),
            Harvester {
                reach: REACH,
                duration: config.harvest_time,
            },
            AutoHarvest,
            Pursue { distance: REACH },
            Flee {
                from: config.flee_from.clone(),
                radius: config.flee_radius,
            },
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(assets.material.clone()),
            Transform::from_translation(home.on_ground()),
            DespawnOnExit(GameState::InLevel),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farmer::testing::{Farm, FarmApp, PLOT_A, PLOT_B, SECOND};
    use crate::mechanics::movement::MoveTo;
    use crate::mechanics::targeting::{Distracted, Tags, Target};
    use crate::testing::{STEP, TestApp};

    #[test]
    fn rabbits_harvest_ripe_crops() {
        let mut farm = Farm::new(1);
        farm.rabbits.count = 1;
        let mut app = farm.start();

        // Ten seconds to ripen, four to walk from home, one to harvest.
        app.advance_by(17 * SECOND);
        assert_eq!(app.held("a"), 1);
    }

    #[test]
    fn two_helpers_claim_distinct_ripe_neighbors_without_an_order() {
        let mut farm = Farm::new(2);
        farm.rabbits.count = 2;
        let mut app = farm.start();
        app.advance_by(2 * SECOND);
        // Both neighbors have ripened, but neither helper has reached its crop yet.
        app.order_at(PLOT_A + Vec2::X).advance_by(12 * SECOND);
        let targets: Vec<_> = app
            .world_mut()
            .query_filtered::<&Target, With<FarmerRabbit>>()
            .iter(app.world())
            .map(|target| target.0)
            .collect();

        assert_eq!(targets.len(), 2);
        assert_ne!(targets[0], targets[1]);
        app.advance_by(7 * SECOND);
        assert_eq!(app.held("a"), 2);
    }

    #[test]
    fn a_rabbit_whose_crop_is_removed_harvests_another_one() {
        let mut farm = Farm::new(2);
        farm.rabbits.count = 1;
        let mut app = farm.start();
        let rabbit = app
            .world_mut()
            .query_filtered::<Entity, With<FarmerRabbit>>()
            .single(app.world())
            .unwrap();

        // The first crop ripens at 11 s, the second at 13 s; the rabbit needs 4 s to walk over.
        app.advance_by(2 * SECOND);
        app.order_at(PLOT_B).advance_by(10 * SECOND);
        let removed = app.world().get::<Target>(rabbit).unwrap().0;

        app.remove_at(PLOT_A).advance_by(3 * SECOND / 2);
        assert!(!app.crops().contains(&removed));
        assert_ne!(
            app.world().get::<Target>(rabbit).map(|target| target.0),
            Some(removed)
        );

        app.advance_by(8 * SECOND);
        assert_eq!(app.held("a"), 1);
    }

    #[test]
    fn rabbits_flee_matching_tags() {
        let mut farm = Farm::new(0);
        farm.rabbits.count = 1;
        let mut app = farm.start();
        let danger = Vec2::new(0.0, 7.0);
        let rabbit_position = |app: &mut App| {
            app.world_mut()
                .query_filtered::<&Transform, With<FarmerRabbit>>()
                .single(app.world())
                .unwrap()
                .translation
                .xz()
        };

        let bystander = app
            .world_mut()
            .spawn((
                Tags::new(["b"]),
                Transform::from_translation(danger.on_ground()),
            ))
            .id();
        app.advance_by(SECOND);
        assert!(rabbit_position(&mut app).distance(danger) < 1.5);

        app.world_mut()
            .entity_mut(bystander)
            .insert(Tags::new(["enemy"]));
        app.advance_by(SECOND);
        assert!(rabbit_position(&mut app).distance(danger) > 1.5);
    }

    #[test]
    fn a_rabbit_resumes_harvesting_after_fleeing() {
        let mut farm = Farm::new(1);
        farm.rabbits.count = 1;
        let mut app = farm.start();

        app.advance_by(12 * SECOND);
        let rabbit = app
            .world_mut()
            .query_filtered::<Entity, With<FarmerRabbit>>()
            .single(app.world())
            .unwrap();
        let crop = app.crops()[0];
        let rabbit_position = app.world().get::<Transform>(rabbit).unwrap().translation;

        assert_eq!(app.world().get::<Target>(rabbit).unwrap().0, crop);
        let danger = app
            .world_mut()
            .spawn((
                Tags::new(["enemy"]),
                Transform::from_translation(rabbit_position + Vec3::X),
            ))
            .id();
        app.update();

        assert!(app.world().get::<Distracted>(rabbit).is_some());
        assert!(app.world().get::<MoveTo>(rabbit).is_some());
        assert!(app.world().get::<Target>(rabbit).is_none());
        assert_eq!(app.held("a"), 0);

        app.world_mut().despawn(danger);
        app.update();

        assert!(app.world().get::<Distracted>(rabbit).is_none());
        assert!(app.world().get::<MoveTo>(rabbit).is_none());

        // Target selection runs before flee recovery, so it can retarget on the next tick.
        app.update();
        assert_eq!(app.world().get::<Target>(rabbit).unwrap().0, crop);

        app.advance_by(10 * SECOND);
        assert_eq!(app.held("a"), 1);
    }

    #[test]
    fn a_fleeing_rabbit_leaves_the_crop_to_another_rabbit() {
        let mut farm = Farm::new(1);
        farm.rabbits.count = 2;
        let mut app = farm.start();
        let rabbits: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<FarmerRabbit>>()
            .iter(app.world())
            .collect();
        let fleeing = rabbits[0];
        app.world_mut()
            .get_mut::<Transform>(fleeing)
            .unwrap()
            .translation = Vec2::new(-8.0, -8.0).on_ground();
        let danger = app
            .world_mut()
            .spawn((
                Tags::new(["enemy"]),
                Transform::from_translation(Vec2::new(-8.5, -8.0).on_ground()),
            ))
            .id();

        // The danger stays next to the fleeing rabbit, away from the other one, while the crop
        // ripens and the other rabbit walks to it.
        for _ in 0..(20 * SECOND).as_micros() / STEP.as_micros() {
            let position = app.world().get::<Transform>(fleeing).unwrap().translation;
            app.world_mut()
                .get_mut::<Transform>(danger)
                .unwrap()
                .translation = position - Vec3::X * 0.5;
            app.update();
        }

        assert!(app.world().get::<Target>(fleeing).is_none());
        assert_eq!(app.held("a"), 1);
    }
}
