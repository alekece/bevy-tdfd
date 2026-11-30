//! Top Dungeon Farmer Defense: a cozy low-poly tower defense with farming.
//!
//! Generic mechanics live in [`mechanics`]; the other modules are game plugins that compose them.
//! [`GamePlugins`] adds every plugin of the game.

mod combat;
mod content;
mod economy;
mod farming;
mod game;
mod growth;
mod guarding;
mod hud;
mod level_flow;
mod map;
pub mod mechanics;
mod movement;
mod recruiting;
mod stage;
mod targeting;
#[cfg(test)]
mod testing;
mod waves;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

use crate::combat::CombatPlugin;
use crate::content::ContentPlugin;
use crate::economy::EconomyPlugin;
use crate::farming::FarmingPlugin;
use crate::game::GamePlugin;
use crate::growth::GrowthPlugin;
use crate::guarding::GuardingPlugin;
use crate::hud::HudPlugin;
use crate::level_flow::LevelFlowPlugin;
use crate::map::MapPlugin;
use crate::movement::MovementPlugin;
use crate::recruiting::RecruitingPlugin;
use crate::stage::StagePlugin;
use crate::targeting::TargetingPlugin;
use crate::waves::WavesPlugin;

/// Every plugin of the game, after Bevy's default plugins.
pub struct GamePlugins;

impl PluginGroup for GamePlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(GamePlugin)
            .add(StagePlugin)
            .add(MapPlugin)
            .add(ContentPlugin)
            .add(MovementPlugin)
            .add(TargetingPlugin)
            .add(GuardingPlugin)
            .add(CombatPlugin)
            .add(GrowthPlugin)
            .add(EconomyPlugin)
            .add(WavesPlugin)
            .add(FarmingPlugin)
            .add(RecruitingPlugin)
            .add(HudPlugin)
            .add(LevelFlowPlugin)
    }
}
