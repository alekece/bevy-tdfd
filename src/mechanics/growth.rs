//! Growth: things that ripen over time.
//!
//! Owns [`Growth`], its rate [`Stat<GrowthRate>`](GrowthRate) and the [`Ripe`] marker. In
//! [`Phase::Progress`], growth advances by the elapsed time times the rate, and an entity that
//! finished growing gets [`Ripe`]. Whoever picks the ripe entity calls [`Growth::reset`] and removes
//! [`Ripe`].

use std::time::Duration;

use bevy::prelude::*;

use crate::mechanics::Phase;
use crate::mechanics::stat::{Stat, StatPlugin};

/// How fast growth advances, as the marker of a [`Stat`]; 1 is the normal speed.
pub struct GrowthRate;

/// Progress towards ripeness.
#[derive(Component, Debug)]
#[require(Stat<GrowthRate> = Stat::new(1.0))]
pub struct Growth {
    timer: Timer,
}

impl Growth {
    /// Starts growing; ripe after `growth_time` at the normal rate.
    pub fn new(growth_time: Duration) -> Self {
        Self {
            timer: Timer::new(growth_time, TimerMode::Once),
        }
    }

    /// Whether growth is complete.
    pub fn is_ripe(&self) -> bool {
        self.timer.is_finished()
    }

    /// Progress from 0 (just started) to 1 (ripe).
    pub fn progress(&self) -> f32 {
        self.timer.fraction()
    }

    /// Starts growing again from the beginning.
    pub fn reset(&mut self) {
        self.timer.reset();
    }

    /// Advances growth by `delta` at the normal rate.
    pub fn advance(&mut self, delta: Duration) {
        self.timer.tick(delta);
    }
}

/// The entity finished growing.
#[derive(Component, Debug)]
#[component(storage = "SparseSet")]
pub struct Ripe;

/// Grows entities with [`Growth`].
pub struct GrowthPlugin;

impl Plugin for GrowthPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(StatPlugin::<GrowthRate>::default())
            .add_systems(FixedUpdate, grow.in_set(Phase::Progress));
    }
}

fn grow(
    mut commands: Commands,
    time: Res<Time>,
    mut growing: Query<(Entity, &mut Growth, &Stat<GrowthRate>, Has<Ripe>)>,
) {
    for (entity, mut growth, rate, ripe) in &mut growing {
        growth.advance(time.delta().mul_f32(rate.value().max(0.0)));

        if growth.is_ripe() && !ripe {
            commands.entity(entity).insert(Ripe);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanics::stat::{ModifierKey, ModifierOf, Multiplier};
    use crate::mechanics::timer::{Lifetime, LifetimePlugin};
    use crate::testing::TestApp;

    fn progress(app: &App, entity: Entity) -> f32 {
        app.world().get::<Growth>(entity).unwrap().progress()
    }

    #[test]
    fn growth_rate_speeds_up_growth_until_the_modifier_expires() {
        let mut app = App::headless();
        app.add_plugins((GrowthPlugin, LifetimePlugin));
        let plain = app
            .world_mut()
            .spawn(Growth::new(Duration::from_secs(10)))
            .id();
        let boosted = app
            .world_mut()
            .spawn(Growth::new(Duration::from_secs(10)))
            .id();
        app.world_mut().spawn((
            ModifierOf(boosted),
            ModifierKey("boost".into()),
            Multiplier::<GrowthRate>::new(3.0),
            Lifetime::new(Duration::from_secs(1)),
        ));

        app.advance_by(Duration::from_secs(2));

        assert!((progress(&app, plain) - 0.2).abs() < 0.01);
        assert!((progress(&app, boosted) - 0.4).abs() < 0.01);
    }

    #[test]
    fn ripe_is_added_when_growth_completes() {
        let mut app = App::headless();
        app.add_plugins(GrowthPlugin);
        let grower = app
            .world_mut()
            .spawn(Growth::new(Duration::from_secs(1)))
            .id();

        app.advance_by(Duration::from_millis(900));

        assert!(app.world().get::<Ripe>(grower).is_none());

        app.advance_by(Duration::from_millis(200));

        assert!(app.world().get::<Ripe>(grower).is_some());
    }
}
