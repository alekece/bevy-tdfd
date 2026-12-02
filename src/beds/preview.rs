//! Cursor feedback for a planting order. Reads the same footprint and site as the farmer; the
//! preview yields to defender placement and the peddler's cargo chooser.

use bevy::prelude::*;

use super::PlantingSites;
use crate::content::Recipes;
use crate::farmer::{Busy, Farmer, SeedConfig};
use crate::game::{GameSet, GameState};
use crate::mechanics::inventory::Inventory;
use crate::mechanics::movement::GroundPosition;
use crate::peddler::ShipmentSelection;
use crate::recruiting::Placement;
use crate::stage::CursorGround;

#[derive(Component)]
struct BedPreview;

#[derive(Resource)]
struct PreviewAssets {
    mesh: Handle<Mesh>,
    available: Handle<StandardMaterial>,
    blocked: Handle<StandardMaterial>,
}

impl FromWorld for PreviewAssets {
    fn from_world(world: &mut World) -> Self {
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Plane3d::default().mesh().size(1.0, 1.0));
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        let mut tint = |base_color| {
            materials.add(StandardMaterial {
                base_color,
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            })
        };

        Self {
            mesh,
            available: tint(Color::srgba(0.9, 0.82, 0.28, 0.65)),
            blocked: tint(Color::srgba(0.95, 0.20, 0.12, 0.65)),
        }
    }
}

pub struct BedPreviewPlugin;

impl Plugin for BedPreviewPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PreviewAssets>()
            .add_systems(OnEnter(GameState::InLevel), spawn_bed_preview)
            .add_systems(Update, preview_planting.in_set(GameSet::Presentation));
    }
}

fn spawn_bed_preview(mut commands: Commands, assets: Res<PreviewAssets>) {
    commands.spawn((
        Name::new("Planting preview"),
        BedPreview,
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.available.clone()),
        Visibility::Hidden,
        DespawnOnExit(GameState::InLevel),
    ));
}

fn preview_planting(
    cursor: Res<CursorGround>,
    seed: Res<SeedConfig>,
    recipes: Res<Recipes>,
    sites: PlantingSites,
    recruiting: Res<Placement>,
    farmer: Single<(&Inventory, Has<Busy>, Has<ShipmentSelection>), With<Farmer>>,
    assets: Res<PreviewAssets>,
    preview: Single<
        (
            &mut Transform,
            &mut Visibility,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        With<BedPreview>,
    >,
) {
    let (mut transform, mut visibility, mut material) = preview.into_inner();
    let (inventory, busy, choosing_cargo) = *farmer;
    let site = cursor
        .0
        .filter(|_| *recruiting == Placement::Idle && !choosing_cargo)
        .and_then(|point| sites.at(point, recipes.crops.get(&seed.crop)?.footprint));

    let Some(site) = site else {
        *visibility = Visibility::Hidden;

        return;
    };

    let bounds = site.area.0;

    *transform = Transform::from_translation(bounds.center().on_ground() + Vec3::Y * 0.03)
        .with_scale(Vec3::new(bounds.width(), 1.0, bounds.height()));
    *visibility = Visibility::Visible;
    material.0 = if site.fits && !busy && inventory.count(&seed.item) > 0 {
        assets.available.clone()
    } else {
        assets.blocked.clone()
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::LevelDefinition;
    use crate::map::Peddler;
    use crate::mechanics::trade::Gold;
    use crate::peddler::PeddlerPlugin;
    use crate::testing::TestApp;

    #[test]
    fn planting_preview_hides_during_cargo_selection_and_returns_on_escape() {
        let level: LevelDefinition =
            ron::from_str(include_str!("../../assets/data/levels/prototype.level.ron")).unwrap();
        let cursor = level.map.beds[0].origin.as_vec2() + Vec2::splat(0.5);
        let mut inventory = Inventory::default();
        inventory.add(&level.seed.item, 1);
        let mut app = App::level();
        app.world_mut().spawn((Farmer, inventory, Gold::new(0)));
        app.world_mut().spawn((Peddler, level.trade));
        app.add_plugins((PeddlerPlugin, BedPreviewPlugin))
            .init_resource::<Placement>()
            .insert_resource(CursorGround(Some(cursor)))
            .insert_resource(level.seed)
            .insert_resource(level.map)
            .insert_resource(level.recipes)
            .insert_resource(level.peddler)
            .insert_resource(level.timeline)
            .enter(GameState::InLevel);
        let preview = app
            .world_mut()
            .query_filtered::<Entity, With<BedPreview>>()
            .single(app.world())
            .unwrap();

        assert_eq!(app.world().get(preview), Some(&Visibility::Visible));
        assert_eq!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(preview)
                .unwrap()
                .0,
            app.world().resource::<PreviewAssets>().available
        );

        for (key, expected) in [
            (KeyCode::KeyS, Visibility::Hidden),
            (KeyCode::Escape, Visibility::Visible),
        ] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();
            assert_eq!(app.world().get(preview), Some(&expected), "{key:?}");
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            app.update();
            assert_eq!(app.world().get(preview), Some(&expected));
        }
    }
}
