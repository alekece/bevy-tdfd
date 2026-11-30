//! Top Dungeon Farmer Defense: a cozy low-poly tower defense with farming.
//!
//! Generic mechanics live in [`mechanics`]; the other modules are game plugins that compose them.
//! [`GamePlugins`] adds every plugin of the game.

mod beds;
mod content;
mod farmer;
mod game;
mod hud;
mod level;
mod level_flow;
mod map;
pub mod mechanics;
mod peddler;
mod rabbits;
mod recruiting;
mod spells;
mod stage;
#[cfg(test)]
mod testing;
mod visuals;
mod waves;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

use crate::beds::BedPreviewPlugin;
use crate::content::ContentPlugin;
use crate::farmer::FarmerPlugin;
use crate::game::GamePlugin;
use crate::hud::HudPlugin;
use crate::level::LevelPlugin;
use crate::level_flow::LevelFlowPlugin;
use crate::map::MapPlugin;
use crate::mechanics::MechanicsPlugins;
use crate::mechanics::flee::FleePlugin;
use crate::mechanics::growth::GrowthPlugin;
use crate::mechanics::guard::GuardPlugin;
use crate::mechanics::harvest::HarvestPlugin;
use crate::mechanics::health::HealthPlugin;
use crate::mechanics::mana::ManaPlugin;
use crate::mechanics::melee::MeleePlugin;
use crate::mechanics::movement::MovementPlugin;
use crate::mechanics::targeting::TargetingPlugin;
use crate::peddler::PeddlerPlugin;
use crate::rabbits::RabbitsPlugin;
use crate::recruiting::RecruitingPlugin;
use crate::spells::SpellsPlugin;
use crate::stage::StagePlugin;
use crate::visuals::VisualsPlugin;
use crate::waves::WavesPlugin;

/// Every plugin of the game, after Bevy's default plugins: the shared mechanics plugins, each
/// mechanic the game uses (added once here, since adding a plugin twice panics) and the game
/// plugins composing them.
pub struct GamePlugins;

impl PluginGroup for GamePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add_group(MechanicsPlugins)
            .add(MovementPlugin)
            .add(TargetingPlugin)
            .add(GuardPlugin)
            .add(HealthPlugin)
            .add(MeleePlugin)
            .add(FleePlugin)
            .add(GrowthPlugin)
            .add(HarvestPlugin)
            .add(PeddlerPlugin)
            .add(ManaPlugin)
            .add(GamePlugin)
            .add(StagePlugin)
            .add(LevelPlugin)
            .add(MapPlugin)
            .add(ContentPlugin)
            .add(WavesPlugin)
            .add(FarmerPlugin)
            .add(RabbitsPlugin)
            .add(SpellsPlugin)
            .add(RecruitingPlugin)
            .add(BedPreviewPlugin)
            .add(VisualsPlugin)
            .add(HudPlugin)
            .add(LevelFlowPlugin)
    }
}
