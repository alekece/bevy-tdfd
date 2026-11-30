//! Visuals: how simulation state looks.
//!
//! Presentation only, in [`GameSet::Presentation`] or in observers: never changes simulation state.
//!
//! - A growing entity with a [`GrowthLook`] scales up with its [`Growth`] and swaps to its ripe
//!   material while [`Ripe`].
//! - Every [`Guard`] gets an area ring on the ground, tied to it by the [`AreaRingOf`]
//!   relationship, so despawning the guard despawns its ring. [`AreaRingAssets`] is shared with the
//!   placement preview.

use bevy::prelude::*;

use crate::game::GameSet;
use crate::mechanics::growth::{Growth, Ripe};
use crate::mechanics::guard::Guard;
use crate::mechanics::movement::{GroundPosition, Home};

/// Smallest scale of an entity that just started growing; it reaches full scale when ripe.
const SEEDLING_SCALE: f32 = 0.4;
/// Height of the ring above the ground, so it does not flicker with it.
const RING_HEIGHT: f32 = 0.02;
const RING_COLOR: Color = Color::srgba(0.9, 0.8, 0.35, 0.2);

/// Materials shown while growing and once ripe.
#[derive(Component, Debug, Clone)]
pub struct GrowthLook {
    pub growing: Handle<StandardMaterial>,
    pub ripe: Handle<StandardMaterial>,
}

/// The ring entity showing the area of the guard it points to.
#[derive(Component, Debug)]
#[relationship(relationship_target = AreaRings)]
pub struct AreaRingOf(pub Entity);

/// The area ring of a guard; despawned with it.
#[derive(Component, Debug)]
#[relationship_target(relationship = AreaRingOf, linked_spawn)]
pub struct AreaRings(Vec<Entity>);

/// Mesh and material shared by every area ring. The mesh has a radius of one world unit and is
/// scaled to the guard's radius.
#[derive(Resource, Debug)]
pub struct AreaRingAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
}

impl FromWorld for AreaRingAssets {
    fn from_world(world: &mut World) -> Self {
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Torus::new(0.94, 1.0));
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: RING_COLOR,
                alpha_mode: AlphaMode::Blend,
                ..default()
            });

        Self { mesh, material }
    }
}

/// Shows crop growth and guard areas.
pub struct VisualsPlugin;

impl Plugin for VisualsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AreaRingAssets>()
            .add_observer(spawn_area_ring)
            .add_systems(Update, show_growth.in_set(GameSet::Presentation));
    }
}

fn show_growth(
    mut growing: Query<(
        &Growth,
        &GrowthLook,
        Has<Ripe>,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    for (growth, look, ripe, mut transform, mut material) in &mut growing {
        transform.scale = Vec3::splat(SEEDLING_SCALE + (1.0 - SEEDLING_SCALE) * growth.progress());

        let wanted = if ripe { &look.ripe } else { &look.growing };

        if material.0 != *wanted {
            material.0 = wanted.clone();
        }
    }
}

fn spawn_area_ring(
    add: On<Add<Guard>>,
    mut commands: Commands,
    guards: Query<(&Guard, &Home)>,
    assets: Res<AreaRingAssets>,
) {
    let Ok((guard, home)) = guards.get(add.entity) else {
        return;
    };

    commands.spawn((
        Name::new("Guard area"),
        AreaRingOf(add.entity),
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.material.clone()),
        Transform::from_translation(home.0.on_ground() + Vec3::Y * RING_HEIGHT)
            .with_scale(Vec3::splat(guard.radius)),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::GameState;
    use crate::testing::TestApp;

    #[test]
    fn guard_ring_despawns_with_guard() {
        let mut app = App::level();
        app.add_plugins(VisualsPlugin).enter(GameState::InLevel);
        let agent = app
            .world_mut()
            .spawn((
                Guard { radius: 3.0 },
                Home(Vec2::ZERO),
                Transform::default(),
            ))
            .id();
        app.update();

        let ring = app.world().get::<AreaRings>(agent).unwrap().0[0];
        assert_eq!(
            app.world().get::<Transform>(ring).unwrap().scale,
            Vec3::splat(3.0)
        );

        app.world_mut().despawn(agent);

        assert!(app.world().get_entity(ring).is_err());
    }
}
