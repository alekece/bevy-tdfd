//! Mana: a pool that spells spend and that regenerates over time.
//!
//! Owns [`Mana`] and its regeneration rate [`Stat<ManaRegeneration>`](ManaRegeneration). In
//! [`Phase::Progress`], mana regenerates by the rate times the elapsed time, up to its maximum.

use bevy::prelude::*;

use crate::mechanics::Phase;
use crate::mechanics::stat::{Stat, StatPlugin};

/// Mana regained per second, as the marker of a [`Stat`].
pub struct ManaRegeneration;

/// A mana pool.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Mana {
    current: f32,
    max: f32,
}

impl Mana {
    /// A full pool of `max` mana.
    pub fn full(max: f32) -> Self {
        Self { current: max, max }
    }

    /// The mana available.
    pub fn current(&self) -> f32 {
        self.current
    }

    /// The most mana the pool holds.
    pub fn max(&self) -> f32 {
        self.max
    }

    /// Whether `cost` mana is available.
    pub fn can_spend(&self, cost: f32) -> bool {
        self.current >= cost
    }

    /// Spends `cost` if it is available. Returns whether it was spent.
    pub fn try_spend(&mut self, cost: f32) -> bool {
        if !self.can_spend(cost) {
            return false;
        }

        self.current -= cost;

        true
    }

    fn regenerate(&mut self, amount: f32) {
        self.current = (self.current + amount).min(self.max);
    }
}

/// Regenerates mana.
pub struct ManaPlugin;

impl Plugin for ManaPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(StatPlugin::<ManaRegeneration>::default())
            .add_systems(FixedUpdate, regenerate.in_set(Phase::Progress));
    }
}

fn regenerate(time: Res<Time>, mut pools: Query<(&mut Mana, &Stat<ManaRegeneration>)>) {
    for (mut mana, rate) in &mut pools {
        mana.regenerate(rate.value() * time.delta_secs());
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::testing::TestApp;

    #[test]
    fn mana_regenerates_up_to_its_maximum() {
        let mut app = App::headless();
        app.add_plugins(ManaPlugin);
        let mut mana = Mana::full(2.0);
        assert!(mana.try_spend(2.0));
        assert!(!mana.try_spend(0.5));
        let pool = app
            .world_mut()
            .spawn((mana, Stat::<ManaRegeneration>::new(1.0)))
            .id();

        app.advance_by(Duration::from_secs(1));

        assert!((app.world().get::<Mana>(pool).unwrap().current() - 1.0).abs() < 0.02);

        app.advance_by(Duration::from_secs(2));

        assert_eq!(app.world().get::<Mana>(pool).unwrap().current(), 2.0);
    }
}
