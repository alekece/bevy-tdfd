//! One ground indicator for the placement preview or the defender under the mouse.
//! Reads recruiting's placement verdict and guard posts; mesh picking identifies the visible body.

use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::picking::{hover::HoverMap, pointer::PointerId};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use crate::content::{Defender, Recipes};
use crate::game::{GameSet, GameState};
use crate::mechanics::guard::{Guard, GuardArea};
use crate::mechanics::movement::{GroundPosition, Home};
use crate::recruiting::{GuardAreas, Placement};
use crate::stage::CursorGround;

/// Above the raised soil and path, but still below the actors.
const GROUND_OVERLAY_HEIGHT: f32 = 0.04;

#[derive(Debug, PartialEq, Eq)]
enum Outline {
    Solid,
    Broken,
}

#[derive(SystemParam)]
struct TerritorySource<'w, 's> {
    placement: Res<'w, Placement>,
    recipes: Res<'w, Recipes>,
    cursor: Res<'w, CursorGround>,
    areas: GuardAreas<'w, 's>,
    hover: Res<'w, HoverMap>,
    defenders: Query<'w, 's, (&'static Guard, &'static Home), With<Defender>>,
}

impl TerritorySource<'_, '_> {
    fn selected(&self) -> Option<(GuardArea, Outline)> {
        let center = self.cursor.0?;

        match &*self.placement {
            Placement::Placing { defender } => {
                let radius = self.recipes.defenders.get(defender)?.sight;
                let outline = if self.areas.fits(center, radius) {
                    Outline::Solid
                } else {
                    Outline::Broken
                };

                Some((GuardArea { center, radius }, outline))
            }
            Placement::Idle => self.hover.get(&PointerId::Mouse)?.keys().find_map(|hit| {
                let (guard, home) = self.defenders.get(*hit).ok()?;

                Some((guard.area(home.0), Outline::Solid))
            }),
        }
    }
}

type TerritoryMaterial = ExtendedMaterial<StandardMaterial, TerritoryLine>;

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
struct TerritoryLine {
    /// Binding 100: linear RGB, then dash count (zero for a solid line).
    #[uniform(100)]
    color_and_dashes: Vec4,
}

impl MaterialExtension for TerritoryLine {
    fn fragment_shader() -> ShaderRef {
        "shaders/guard_territory.wgsl".into()
    }
}

#[derive(Resource)]
struct IndicatorAssets {
    mesh: Handle<Mesh>,
    solid: Handle<TerritoryMaterial>,
    broken: Handle<TerritoryMaterial>,
}

impl FromWorld for IndicatorAssets {
    fn from_world(world: &mut World) -> Self {
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Plane3d::default().mesh().size(2.0, 2.0));
        let mut materials = world.resource_mut::<Assets<TerritoryMaterial>>();
        let mut line = |color_and_dashes| {
            materials.add(TerritoryMaterial {
                base: StandardMaterial {
                    alpha_mode: AlphaMode::Blend,
                    ..default()
                },
                extension: TerritoryLine { color_and_dashes },
            })
        };

        Self {
            mesh,
            solid: line(Vec4::new(1.0, 0.65, 0.12, 0.0)),
            broken: line(Vec4::new(1.0, 0.035, 0.025, 24.0)),
        }
    }
}

#[derive(Component)]
struct TerritoryIndicator;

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
        .add_systems(OnEnter(GameState::InLevel), spawn_indicator)
        .add_systems(Update, show_territory.in_set(GameSet::Presentation));
    }
}

fn spawn_indicator(mut commands: Commands, assets: Res<IndicatorAssets>) {
    commands.spawn((
        Name::new("Guard territory"),
        TerritoryIndicator,
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.solid.clone()),
        Visibility::Hidden,
        NotShadowCaster,
        Pickable::IGNORE,
        DespawnOnExit(GameState::InLevel),
    ));
}

fn show_territory(
    source: TerritorySource,
    assets: Res<IndicatorAssets>,
    indicator: Single<
        (
            &mut Transform,
            &mut Visibility,
            &mut MeshMaterial3d<TerritoryMaterial>,
        ),
        With<TerritoryIndicator>,
    >,
) {
    let (mut transform, mut visibility, mut material) = indicator.into_inner();

    let Some((area, outline)) = source.selected() else {
        visibility.set_if_neq(Visibility::Hidden);

        return;
    };

    transform.set_if_neq(
        Transform::from_translation(area.center.on_ground() + Vec3::Y * GROUND_OVERLAY_HEIGHT)
            .with_scale(Vec3::splat(area.radius)),
    );
    visibility.set_if_neq(Visibility::Visible);

    let line = match outline {
        Outline::Solid => &assets.solid,
        Outline::Broken => &assets.broken,
    };

    if material.0 != *line {
        material.0 = line.clone();
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use bevy::ecs::system::RunSystemOnce;
    use bevy::picking::backend::HitData;

    use super::*;
    use crate::content::testing::defender;
    use crate::mechanics::movement::Bounds;
    use crate::testing::TestApp;

    fn territory_app() -> App {
        let mut app = App::level();

        app.init_resource::<HoverMap>()
            .init_resource::<Placement>()
            .insert_resource(CursorGround(Some(Vec2::new(1.0, 0.0))))
            .insert_resource(Bounds::square(9.5))
            .insert_resource(Recipes {
                defenders: BTreeMap::from([("guard".into(), defender(4.0))]),
                ..default()
            });

        app
    }

    fn selected(app: &mut App) -> Option<(GuardArea, Outline)> {
        app.world_mut()
            .run_system_once(|source: TerritorySource| source.selected())
            .unwrap()
    }

    fn hover(app: &mut App, entity: Entity) {
        app.world_mut()
            .resource_mut::<HoverMap>()
            .entry(PointerId::Mouse)
            .or_default()
            .insert(entity, HitData::new(Entity::PLACEHOLDER, 1.0, None, None));
    }

    #[test]
    fn indicator_tracks_valid_and_blocked_placement_then_hides_without_a_hit() {
        let mut app = territory_app();

        app.init_asset::<TerritoryMaterial>()
            .init_resource::<IndicatorAssets>()
            .add_systems(Update, show_territory)
            .insert_resource(Placement::Placing {
                defender: "guard".into(),
            });
        let indicator = app
            .world_mut()
            .spawn((
                TerritoryIndicator,
                Visibility::Hidden,
                Transform::default(),
                MeshMaterial3d::<TerritoryMaterial>::default(),
            ))
            .id();
        let assets = app.world().resource::<IndicatorAssets>();

        for (cursor, line) in [
            (Vec2::new(1.0, -2.0), assets.solid.clone()),
            (Vec2::new(10.0, 3.0), assets.broken.clone()),
        ] {
            app.insert_resource(CursorGround(Some(cursor)));
            app.update();
            let entity = app.world().entity(indicator);

            assert_eq!(entity.get::<Visibility>(), Some(&Visibility::Visible));
            assert_eq!(
                entity.get::<Transform>(),
                Some(
                    &Transform::from_xyz(cursor.x, GROUND_OVERLAY_HEIGHT, cursor.y)
                        .with_scale(Vec3::splat(4.0))
                )
            );
            assert_eq!(
                entity.get::<MeshMaterial3d<TerritoryMaterial>>().unwrap().0,
                line
            );
        }

        app.insert_resource(Placement::Idle);
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(indicator),
            Some(&Visibility::Hidden)
        );
    }

    #[test]
    fn idle_territory_requires_a_defender_hit_and_stays_at_its_post() {
        let mut app = territory_app();
        let guard = app
            .world_mut()
            .spawn((
                Defender,
                Guard { radius: 3.0 },
                Home(Vec2::ZERO),
                Transform::from_xyz(1.0, 0.6, 0.0),
            ))
            .id();

        assert_eq!(selected(&mut app), None);
        hover(&mut app, guard);
        assert_eq!(
            selected(&mut app),
            Some((
                GuardArea {
                    center: Vec2::ZERO,
                    radius: 3.0,
                },
                Outline::Solid
            ))
        );

        app.world_mut().despawn(guard);
        assert_eq!(selected(&mut app), None);
    }

    #[test]
    fn placement_overrides_hover_and_uses_the_cursor_even_for_blocked_spots() {
        let mut app = territory_app();
        let guard = app
            .world_mut()
            .spawn((Defender, Guard { radius: 3.0 }))
            .id();
        hover(&mut app, guard);
        app.insert_resource(Placement::Placing {
            defender: "guard".into(),
        });

        for (x, outline) in [
            (1.0, Outline::Broken),
            (7.0, Outline::Solid),
            (10.0, Outline::Broken),
        ] {
            let center = Vec2::new(x, 0.0);
            app.insert_resource(CursorGround(Some(center)));
            assert_eq!(
                selected(&mut app),
                Some((
                    GuardArea {
                        center,
                        radius: 4.0
                    },
                    outline
                ))
            );
        }

        app.insert_resource(CursorGround(None));
        assert_eq!(selected(&mut app), None);
    }
}
