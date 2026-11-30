//! Cursor feedback for a planting order. Reads the same footprint and site as the farmer; the
//! defender placement tool takes visual priority while it is active.

use bevy::prelude::*;

use super::PlantingSites;
use crate::content::Recipes;
use crate::farmer::{Busy, Farmer, SeedConfig};
use crate::game::{GameSet, GameState};
use crate::mechanics::inventory::Inventory;
use crate::mechanics::movement::GroundPosition;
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
    farmer: Single<(&Inventory, Has<Busy>), With<Farmer>>,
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
    let site = cursor
        .0
        .filter(|_| *recruiting == Placement::Idle)
        .and_then(|point| sites.at(point, recipes.crops.get(&seed.crop)?.footprint));

    let Some(site) = site else {
        *visibility = Visibility::Hidden;

        return;
    };

    let bounds = site.area.0;
    let (inventory, busy) = *farmer;

    *transform = Transform::from_translation(bounds.center().on_ground() + Vec3::Y * 0.03)
        .with_scale(Vec3::new(bounds.width(), 1.0, bounds.height()));
    *visibility = Visibility::Visible;
    material.0 = if site.fits && !busy && inventory.count(&seed.item) > 0 {
        assets.available.clone()
    } else {
        assets.blocked.clone()
    };
}
