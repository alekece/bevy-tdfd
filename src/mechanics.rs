//! Generic mechanics: behaviours that could be extracted from this game.
//!
//! A mechanic owns one behaviour, its components and the systems that run it, and never names game
//! content. Every mechanic puts its `FixedUpdate` systems in one [`Phase`]; [`PhasePlugin`] chains
//! the phases, so the priority between behaviours is the phase order instead of knowledge of each
//! other. Game plugins gate the phases (see `game.rs`); mechanics never order themselves against
//! other plugins.

pub mod flee;
pub mod growth;
pub mod guard;
pub mod harvest;
pub mod health;
pub mod inventory;
pub mod mana;
pub mod melee;
pub mod movement;
pub mod stat;
pub mod targeting;
pub mod timer;
pub mod trade;

use bevy::app::PluginGroupBuilder;
use bevy::prelude::*;

use crate::mechanics::timer::LifetimePlugin;

/// The steps of one simulation tick, in order.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    /// New entities enter.
    Spawn,
    /// Agents pick a target.
    Choose,
    /// Fallback destinations for agents with nothing better to do.
    Steer,
    /// Behaviours that overrule the others.
    Override,
    /// Agents move.
    Move,
    /// Positions are corrected after moving.
    Constrain,
    /// Continuous processes advance.
    Progress,
    /// States derived from the new world.
    Sense,
    /// Timers advance and announce when they finish.
    Tick,
    /// Reactions to finished timers.
    React,
    /// Consequences, such as damage and deaths.
    Resolve,
}

/// Chains the [`Phase`] sets in `FixedUpdate`.
pub struct PhasePlugin;

impl Plugin for PhasePlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            FixedUpdate,
            (
                Phase::Spawn,
                Phase::Choose,
                Phase::Steer,
                Phase::Override,
                Phase::Move,
                Phase::Constrain,
                Phase::Progress,
                Phase::Sense,
                Phase::Tick,
                Phase::React,
                Phase::Resolve,
            )
                .chain(),
        );
    }
}

/// The shared mechanics plugins: the phases and lifetimes. Each other mechanic is added once, by the
/// game's plugin group.
pub struct MechanicsPlugins;

impl PluginGroup for MechanicsPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(PhasePlugin)
            .add(LifetimePlugin)
    }
}
