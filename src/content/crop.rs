//! Crop recipes: the crop variants and the components a planted crop spawns with.

use std::time::Duration;

use bevy::prelude::*;
use serde::Deserialize;

use crate::beds::PlantedArea;
use crate::content::effect::Effect;
use crate::content::visual::CropVisual;
use crate::content::{CROP_TAG, Crop, CropLook};
use crate::game::GameState;
use crate::level::validate::{LevelError, LevelValue, Validate};
use crate::mechanics::growth::Growth;
use crate::mechanics::harvest::Harvestable;
use crate::mechanics::health::Health;
use crate::mechanics::movement::GroundPosition;
use crate::mechanics::targeting::Tags;
use crate::visuals::GrowthLook;

/// A crop variant. Harvesting it gives items named after its id.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CropRecipe {
    /// Occupied columns and rows, independent of the growing and ripe visuals.
    pub footprint: UVec2,
    pub health: f32,
    /// Time for a planted or harvested crop to ripen.
    #[serde(with = "humantime_serde")]
    pub growth_time: Duration,
    /// Items gained per harvest.
    #[serde(rename = "yield")]
    pub harvest_yield: u32,
    /// What eating one harvested item does, if it is edible.
    pub eat: Option<Effect>,
    pub visual: CropVisual,
}

impl CropRecipe {
    /// Plants the crop `id` in the reserved cells.
    pub(super) fn spawn(
        &self,
        commands: &mut Commands,
        look: Option<&CropLook>,
        id: &str,
        area: PlantedArea,
    ) -> Entity {
        let mut crop = commands.spawn((
            Name::new(id.to_owned()),
            Crop,
            area,
            Tags::new([CROP_TAG, id]),
            Health::new(self.health),
            Growth::new(self.growth_time),
            Harvestable {
                item: id.to_owned(),
                amount: self.harvest_yield,
            },
            Transform::from_translation(
                area.0.center().on_ground() + Vec3::Y * self.visual.shape.height(),
            ),
            DespawnOnExit(GameState::InLevel),
        ));

        if let Some(look) = look {
            crop.insert((
                Mesh3d(look.mesh.clone()),
                MeshMaterial3d(look.growing.clone()),
                GrowthLook {
                    growing: look.growing.clone(),
                    ripe: look.ripe.clone(),
                },
            ));
        }

        crop.id()
    }
}

impl Validate for CropRecipe {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.footprint
            .as_vec2()
            .positive(&format!("{field}.footprint"))?;
        self.health.positive(&format!("{field}.health"))?;
        self.growth_time.positive(&format!("{field}.growth_time"))?;

        if let Some(eat) = &self.eat {
            eat.validate(&format!("{field}.eat"))?;
        }

        self.visual.validate(&format!("{field}.visual"))
    }
}
