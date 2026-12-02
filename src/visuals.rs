//! Visuals: how simulation state looks.
//!
//! A growing entity with a [`GrowthLook`] scales up with its [`Growth`] and swaps to its ripe
//! material while [`Ripe`]. [`territory`] marks defender posts and previews placement.
//! Neither changes simulation state.

mod territory;

use bevy::prelude::*;

use crate::game::GameSet;
use crate::mechanics::growth::{Growth, Ripe};

/// Smallest scale of an entity that just started growing; it reaches full scale when ripe.
const SEEDLING_SCALE: f32 = 0.4;

/// Materials shown while growing and once ripe.
#[derive(Component, Debug, Clone)]
pub struct GrowthLook {
    pub growing: Handle<StandardMaterial>,
    pub ripe: Handle<StandardMaterial>,
}

/// Shows crop growth and guard areas.
pub struct VisualsPlugin;

impl Plugin for VisualsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(territory::TerritoryPlugin)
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
