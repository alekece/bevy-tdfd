//! Ground wards show each defender's `Guard` at its `Home`, not at its moving body.
//! A separate cursor preview uses recruiting's placement verdict; mesh picking emphasizes a post.

use std::time::Duration;

use bevy::light::NotShadowCaster;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::picking::{hover::HoverMap, pointer::PointerId};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::content::{Defender, Recipes};
use crate::game::{GameSet, GameState};
use crate::mechanics::guard::{Guard, GuardArea};
use crate::mechanics::movement::{GroundPosition, Home};
use crate::recruiting::{GuardAreas, Placement};
use crate::stage::CursorGround;

/// Above the raised soil and path, but still below the actors.
const GROUND_OVERLAY_HEIGHT: f32 = 0.04;
const PULSE_DURATION: Duration = Duration::from_millis(650);

type TerritoryMaterial = ExtendedMaterial<StandardMaterial, TerritoryLine>;

#[derive(Clone, Debug, Reflect, ShaderType)]
struct LineStyle {
    color: Vec4,
    width: f32,
    dashes: f32,
    crest: u32,
}

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
struct TerritoryLine {
    /// Binding 100: linear RGBA, rim width as a fraction of radius, dash count and crest flag.
    #[uniform(100)]
    style: LineStyle,
}

impl MaterialExtension for TerritoryLine {
    fn fragment_shader() -> ShaderRef {
        "shaders/guard_territory.wgsl".into()
    }
}

#[derive(Resource)]
struct IndicatorAssets {
    mesh: Handle<Mesh>,
    quiet: Handle<TerritoryMaterial>,
    bright: Handle<TerritoryMaterial>,
    blocked: Handle<TerritoryMaterial>,
    pulse: Handle<TerritoryMaterial>,
}

impl FromWorld for IndicatorAssets {
    fn from_world(world: &mut World) -> Self {
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Plane3d::default().mesh().size(2.0, 2.0));
        let mut materials = world.resource_mut::<Assets<TerritoryMaterial>>();
        let mut line = |color, width, dashes, crest| {
            materials.add(TerritoryMaterial {
                base: StandardMaterial {
                    alpha_mode: AlphaMode::Blend,
                    ..default()
                },
                extension: TerritoryLine {
                    style: LineStyle {
                        color,
                        width,
                        dashes,
                        crest,
                    },
                },
            })
        };
        let ivory = Vec3::new(1.0, 0.89, 0.69);

        Self {
            mesh,
            quiet: line(ivory.extend(0.52), 0.024, 0.0, 1),
            bright: line(ivory.extend(0.97), 0.038, 0.0, 1),
            blocked: line(Vec4::new(0.80, 0.18, 0.075, 0.98), 0.048, 20.0, 1),
            pulse: line(ivory.extend(0.60), 0.028, 0.0, 0),
        }
    }
}

impl IndicatorAssets {
    fn mark(&self, material: &Handle<TerritoryMaterial>) -> impl Bundle {
        (
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(material.clone()),
            NotShadowCaster,
            Pickable::IGNORE,
        )
    }

    fn ground_transform(area: GuardArea) -> Transform {
        Transform::from_translation(area.center.on_ground() + Vec3::Y * GROUND_OVERLAY_HEIGHT)
            .with_scale(Vec3::splat(area.radius))
    }
}

/// Ownership without transform inheritance: a patrol must never drag its ward.
#[derive(Component)]
#[relationship(relationship_target = PostWard)]
struct WardOf(Entity);

#[derive(Component)]
#[relationship_target(relationship = WardOf, linked_spawn)]
struct PostWard(Entity);

#[derive(Component)]
struct PlacementPreview;

#[derive(Component)]
struct PlacementPulse {
    started: Duration,
}

pub(super) struct TerritoryPlugin;

impl Plugin for TerritoryPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            MeshPickingPlugin,
            MaterialPlugin::<TerritoryMaterial>::default(),
        ))
        // A ray exactly on a capsule's front triangle seam can still hit its rear surface.
        .register_required_components::<Defender, RayCastBackfaces>()
        .init_resource::<IndicatorAssets>()
        .add_systems(OnEnter(GameState::InLevel), spawn_preview)
        .add_systems(
            Update,
            (
                (spawn_wards, (show_wards, expand_pulses)).chain(),
                show_preview,
            )
                .in_set(GameSet::Presentation),
        );
    }
}

fn spawn_preview(mut commands: Commands, assets: Res<IndicatorAssets>) {
    commands.spawn((
        Name::new("Placement preview"),
        PlacementPreview,
        assets.mark(&assets.bright),
        Visibility::Hidden,
        DespawnOnExit(GameState::InLevel),
    ));
}

fn spawn_wards(
    mut commands: Commands,
    assets: Res<IndicatorAssets>,
    time: Res<Time>,
    defenders: Query<Entity, (With<Defender>, With<Guard>, With<Home>, Without<PostWard>)>,
) {
    for defender in &defenders {
        commands.spawn((
            Name::new("Defender area"),
            WardOf(defender),
            assets.mark(&assets.quiet),
            DespawnOnExit(GameState::InLevel),
            children![(
                Name::new("Placement pulse"),
                PlacementPulse {
                    started: time.elapsed()
                },
                assets.mark(&assets.pulse),
            )],
        ));
    }
}

fn show_wards(
    mut commands: Commands,
    assets: Res<IndicatorAssets>,
    hover: Res<HoverMap>,
    defenders: Query<(&Guard, &Home), With<Defender>>,
    mut wards: Query<(
        Entity,
        &WardOf,
        &mut Transform,
        &mut MeshMaterial3d<TerritoryMaterial>,
    )>,
) {
    let mouse = hover.get(&PointerId::Mouse);

    for (entity, ward, mut transform, mut material) in &mut wards {
        let Ok((guard, home)) = defenders.get(ward.0) else {
            commands.entity(entity).despawn();

            continue;
        };

        transform.set_if_neq(IndicatorAssets::ground_transform(guard.area(home.0)));
        let line = if mouse.is_some_and(|hits| hits.contains_key(&ward.0)) {
            &assets.bright
        } else {
            &assets.quiet
        };

        if material.0 != *line {
            material.0 = line.clone();
        }
    }
}

fn expand_pulses(
    mut commands: Commands,
    time: Res<Time>,
    mut pulses: Query<(Entity, &PlacementPulse, &mut Transform)>,
) {
    for (entity, pulse, mut transform) in &mut pulses {
        let elapsed = time.elapsed() - pulse.started;

        if elapsed >= PULSE_DURATION {
            commands.entity(entity).despawn();

            continue;
        }

        let progress = elapsed.div_duration_f32(PULSE_DURATION);
        transform.scale = Vec3::splat(0.12 + 0.88 * progress);
    }
}

fn show_preview(
    placement: Res<Placement>,
    recipes: Res<Recipes>,
    cursor: Res<CursorGround>,
    areas: GuardAreas,
    assets: Res<IndicatorAssets>,
    preview: Single<
        (
            &mut Transform,
            &mut Visibility,
            &mut MeshMaterial3d<TerritoryMaterial>,
        ),
        With<PlacementPreview>,
    >,
) {
    let (mut transform, mut visibility, mut material) = preview.into_inner();
    let area = match (&*placement, cursor.0) {
        (Placement::Placing { defender }, Some(center)) => {
            recipes.defenders.get(defender).map(|recipe| GuardArea {
                center,
                radius: recipe.sight,
            })
        }
        _ => None,
    };

    let Some(area) = area else {
        visibility.set_if_neq(Visibility::Hidden);

        return;
    };

    transform.set_if_neq(IndicatorAssets::ground_transform(area));
    visibility.set_if_neq(Visibility::Visible);
    let line = if areas.fits(area.center, area.radius) {
        &assets.bright
    } else {
        &assets.blocked
    };

    if material.0 != *line {
        material.0 = line.clone();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use bevy::picking::{PickingSystems, backend::HitData};

    use super::*;
    use crate::content::testing::defender;
    use crate::mechanics::movement::Bounds;
    use crate::testing::TestApp;

    fn territory_app() -> App {
        let mut app = App::level();

        app.add_plugins(TerritoryPlugin)
            // Drive the hover map directly; headless tests have no screen rays.
            .configure_sets(PreUpdate, PickingSystems::Backend.run_if(|| false))
            .init_resource::<HoverMap>()
            .init_resource::<Placement>()
            .init_resource::<CursorGround>()
            .insert_resource(Bounds::square(9.5))
            .insert_resource(Recipes {
                defenders: BTreeMap::from([("guard".into(), defender(4.0))]),
                ..default()
            })
            .enter(GameState::InLevel);

        app
    }

    fn post(app: &mut App, x: f32) -> Entity {
        app.world_mut()
            .spawn((
                Defender,
                Guard { radius: 2.0 },
                Home(Vec2::new(x, 0.0)),
                Transform::default(),
            ))
            .id()
    }

    fn material(app: &App, mark: Entity) -> &Handle<TerritoryMaterial> {
        &app.world()
            .get::<MeshMaterial3d<TerritoryMaterial>>(mark)
            .unwrap()
            .0
    }

    #[test]
    fn two_defenders_keep_visible_wards_without_hover() {
        let mut app = territory_app();
        let left = post(&mut app, -4.0);
        let right = post(&mut app, 4.0);
        app.update();

        let ward = app.world().get::<PostWard>(left).unwrap().0;
        let other = app.world().get::<PostWard>(right).unwrap().0;
        let assets = app.world().resource::<IndicatorAssets>();
        let (quiet, bright) = (assets.quiet.clone(), assets.bright.clone());

        for (entity, x) in [(ward, -4.0), (other, 4.0)] {
            assert_ne!(
                app.world().get::<Visibility>(entity),
                Some(&Visibility::Hidden)
            );
            let transform = app.world().get::<Transform>(entity).unwrap();
            assert_eq!(
                transform.translation,
                Vec3::new(x, GROUND_OVERLAY_HEIGHT, 0.0)
            );
            assert_eq!(transform.scale, Vec3::splat(2.0));
            assert_eq!(material(&app, entity), &quiet);
        }

        app.world_mut()
            .get_mut::<Transform>(left)
            .unwrap()
            .translation = Vec3::X;
        app.world_mut()
            .resource_mut::<HoverMap>()
            .entry(PointerId::Mouse)
            .or_default()
            .insert(left, HitData::new(Entity::PLACEHOLDER, 1.0, None, None));
        app.update();
        assert_eq!(
            app.world().get::<Transform>(ward).unwrap().translation.x,
            -4.0
        );
        assert_eq!(material(&app, ward), &bright);
        assert_eq!(material(&app, other), &quiet);

        app.world_mut().resource_mut::<HoverMap>().clear();
        app.update();
        assert_eq!(material(&app, ward), &quiet);
    }

    #[test]
    fn cursor_preview_never_replaces_the_existing_post() {
        let mut app = territory_app();
        let guard = post(&mut app, 0.0);
        app.insert_resource(Placement::Placing {
            defender: "guard".into(),
        });
        app.update();
        let ward = app.world().get::<PostWard>(guard).unwrap().0;
        let world = app.world_mut();
        let preview = world
            .query_filtered::<Entity, With<PlacementPreview>>()
            .single(world)
            .unwrap();
        let assets = world.resource::<IndicatorAssets>();
        let (bright, blocked, quiet) = (
            assets.bright.clone(),
            assets.blocked.clone(),
            assets.quiet.clone(),
        );

        for (x, line) in [(1.0, &blocked), (6.0, &bright), (10.0, &blocked)] {
            app.insert_resource(CursorGround(Some(Vec2::new(x, 0.0))));
            app.update();
            assert_eq!(
                app.world().get::<Visibility>(preview),
                Some(&Visibility::Visible)
            );
            let transform = app.world().get::<Transform>(preview).unwrap();
            assert_eq!(
                transform.translation,
                Vec3::new(x, GROUND_OVERLAY_HEIGHT, 0.0)
            );
            assert_eq!(transform.scale, Vec3::splat(4.0));
            assert_eq!(material(&app, preview), line);
            assert_eq!(material(&app, ward), &quiet);
            assert_ne!(
                app.world().get::<Visibility>(ward),
                Some(&Visibility::Hidden)
            );
        }

        app.insert_resource(CursorGround(None));
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(preview),
            Some(&Visibility::Hidden)
        );
        app.insert_resource(Placement::Idle);
        app.insert_resource(CursorGround(Some(Vec2::ZERO)));
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(preview),
            Some(&Visibility::Hidden)
        );
        assert_ne!(
            app.world().get::<Visibility>(ward),
            Some(&Visibility::Hidden)
        );
    }

    #[test]
    fn ward_follows_changes_to_the_guard_area_not_the_recipe() {
        let mut app = territory_app();
        let defender = post(&mut app, 4.0);
        app.update();
        let ward = app.world().get::<PostWard>(defender).unwrap().0;

        app.world_mut()
            .entity_mut(defender)
            .insert((Home(Vec2::Y), Guard { radius: 1.5 }));
        app.update();
        let transform = app.world().get::<Transform>(ward).unwrap();
        assert_eq!(
            transform.translation,
            Vec3::new(0.0, GROUND_OVERLAY_HEIGHT, 1.0)
        );
        assert_eq!(transform.scale, Vec3::splat(1.5));

        app.world_mut().entity_mut(defender).remove::<Guard>();
        app.update();
        assert!(app.world().get_entity(ward).is_err());
        assert!(app.world().get::<PostWard>(defender).is_none());
    }

    #[test]
    fn pulse_expands_once_and_marks_despawn_with_their_owner_or_level() {
        let mut app = territory_app();
        let first = post(&mut app, -4.0);
        app.update();
        let ward = app.world().get::<PostWard>(first).unwrap().0;
        let pulse = app.world().get::<Children>(ward).unwrap()[0];
        let start = app.world().get::<Transform>(pulse).unwrap().scale.x;
        app.advance_by(PULSE_DURATION / 2);
        let halfway = app.world().get::<Transform>(pulse).unwrap().scale.x;
        assert!(start < halfway && halfway < 1.0);
        app.advance_by(PULSE_DURATION * 2);
        assert!(app.world().get_entity(pulse).is_err());
        assert!(app.world().get::<Children>(ward).is_none());
        assert_eq!(app.world().get::<PostWard>(first).unwrap().0, ward);

        let second = post(&mut app, 4.0);
        app.update();
        let other = app.world().get::<PostWard>(second).unwrap().0;
        let other_pulse = app.world().get::<Children>(other).unwrap()[0];
        app.world_mut().despawn(second);
        assert!(app.world().get_entity(other).is_err());
        assert!(app.world().get_entity(other_pulse).is_err());
        app.enter(GameState::Results);
        let world = app.world_mut();
        assert_eq!(
            world
                .query::<&MeshMaterial3d<TerritoryMaterial>>()
                .iter(world)
                .count(),
            0
        );
    }
}
