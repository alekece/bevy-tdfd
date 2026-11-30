//! Health and damage.
//!
//! Owns [`Health`] and the [`Damage`] message. Any plugin can write [`Damage`]; in
//! [`Phase::Resolve`] it is applied and entities whose health reaches zero are despawned. Attackers
//! never touch their target's components directly.

use bevy::prelude::*;

use crate::mechanics::Phase;

/// An entity's remaining health.
#[derive(Component, Debug)]
pub struct Health {
    current: f32,
    max: f32,
}

impl Health {
    /// Creates an entity with full `max` health.
    pub fn new(max: f32) -> Self {
        Self { current: max, max }
    }

    /// Current health.
    pub fn current(&self) -> f32 {
        self.current
    }

    /// Maximum health.
    pub fn max(&self) -> f32 {
        self.max
    }

    /// Removes `amount` health and returns whether none is left.
    fn apply(&mut self, amount: f32) -> bool {
        self.current = (self.current - amount.max(0.0)).max(0.0);

        self.current == 0.0
    }
}

/// A request to damage an entity, applied in [`Phase::Resolve`].
#[derive(Message, Debug, Clone, Copy)]
pub struct Damage {
    /// The damaged entity.
    pub target: Entity,
    /// Health removed.
    pub amount: f32,
}

/// Applies damage and removes defeated entities.
pub struct HealthPlugin;

impl Plugin for HealthPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Damage>()
            .add_systems(FixedUpdate, apply_damage.in_set(Phase::Resolve));
    }
}

fn apply_damage(
    mut commands: Commands,
    mut damage_messages: MessageReader<Damage>,
    mut health: Query<&mut Health>,
) {
    for damage in damage_messages.read() {
        let Ok(mut health) = health.get_mut(damage.target) else {
            continue;
        };

        if health.current() == 0.0 {
            continue;
        }

        if health.apply(damage.amount) {
            commands.entity(damage.target).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::testing::TestApp;

    #[test]
    fn damage_reduces_health_and_lethal_damage_despawns_entity() {
        let mut app = App::headless();
        app.add_plugins(HealthPlugin);
        let target = app.world_mut().spawn(Health::new(10.0)).id();

        assert_eq!(app.world().get::<Health>(target).unwrap().max(), 10.0);

        app.world_mut().write_message(Damage {
            target,
            amount: 4.0,
        });
        app.advance_by(Duration::from_secs(1));

        assert_eq!(app.world().get::<Health>(target).unwrap().current(), 6.0);

        app.world_mut().write_message(Damage {
            target,
            amount: 6.0,
        });
        app.advance_by(Duration::from_secs(1));

        assert!(app.world().get_entity(target).is_err());
    }
}
