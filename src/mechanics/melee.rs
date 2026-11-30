//! Melee attacks: hitting the target at a fixed interval while it is in reach.
//!
//! Owns [`Melee`], [`Stat<MeleeDamage>`](MeleeDamage), [`MeleeCooldown`] and [`InReach`]. In
//! [`Phase::Sense`] an attacker gets [`InReach`] while its `Target` is within range; the cooldown
//! only advances in reach; in [`Phase::React`], when it finishes, an attacker still in reach writes
//! health's `Damage`.

use std::time::Duration;

use bevy::prelude::*;

use crate::mechanics::Phase;
use crate::mechanics::health::Damage;
use crate::mechanics::stat::{Stat, StatPlugin};
use crate::mechanics::targeting::Target;
use crate::mechanics::timer::{TimerFinished, TimerPlugin, WhenIdle};

/// Slack on melee reach for float error once an attacker stopped at its range, in world units.
const REACH_TOLERANCE: f32 = 0.01;

/// Health removed per hit, as the marker of a [`Stat`].
pub struct MeleeDamage;

/// A close-range attack on the entity's `Target`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Melee {
    /// Distance at which the attack hits, in world units.
    pub range: f32,
}

impl Melee {
    /// Whether a target `distance` world units away is in reach.
    pub fn reaches(&self, distance: f32) -> bool {
        distance <= self.range + REACH_TOLERANCE
    }
}

/// Time between hits; only advances while the target is in reach.
#[derive(Component, Debug, Clone, Deref, DerefMut)]
pub struct MeleeCooldown(pub Timer);

impl MeleeCooldown {
    /// A cooldown that first finishes `interval` after the target comes in reach.
    pub fn new(interval: Duration) -> Self {
        Self(Timer::new(interval, TimerMode::Repeating))
    }
}

/// The attacker's target is within its melee range.
#[derive(Component, Debug)]
#[component(storage = "SparseSet")]
pub struct InReach;

/// Runs melee attacks.
pub struct MeleePlugin;

impl Plugin for MeleePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            StatPlugin::<MeleeDamage>::default(),
            TimerPlugin::<MeleeCooldown>::default()
                .active_when::<With<InReach>>()
                .when_idle(WhenIdle::Pause),
        ))
        .add_systems(
            FixedUpdate,
            (
                sense_reach.in_set(Phase::Sense),
                strike.in_set(Phase::React),
            ),
        );
    }
}

fn sense_reach(
    mut commands: Commands,
    attackers: Query<(Entity, &Transform, &Melee, Option<&Target>, Has<InReach>)>,
    targets: Query<&Transform>,
) {
    for (attacker, transform, melee, target, in_reach) in &attackers {
        let reaches = target
            .and_then(|target| targets.get(target.0).ok())
            .is_some_and(|target| {
                melee.reaches(transform.translation.xz().distance(target.translation.xz()))
            });

        if reaches && !in_reach {
            commands.entity(attacker).insert(InReach);
        } else if !reaches && in_reach {
            commands.entity(attacker).remove::<InReach>();
        }
    }
}

fn strike(
    mut finished: MessageReader<TimerFinished<MeleeCooldown>>,
    attackers: Query<(&Target, &Stat<MeleeDamage>), With<InReach>>,
    mut damage: MessageWriter<Damage>,
) {
    for cooldown in finished.read() {
        let Ok((target, amount)) = attackers.get(cooldown.entity) else {
            continue;
        };

        damage.write(Damage {
            target: target.0,
            amount: amount.value(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanics::health::{Health, HealthPlugin};
    use crate::testing::TestApp;

    fn app() -> (App, Entity, Entity) {
        let mut app = App::headless();
        app.add_plugins((HealthPlugin, MeleePlugin));
        let target = app
            .world_mut()
            .spawn((Health::new(10.0), Transform::from_xyz(5.0, 0.0, 0.0)))
            .id();
        let attacker = app
            .world_mut()
            .spawn((
                Melee { range: 1.0 },
                Stat::<MeleeDamage>::new(1.0),
                MeleeCooldown::new(Duration::from_secs(1)),
                Target(target),
                Transform::default(),
            ))
            .id();

        (app, target, attacker)
    }

    fn health(app: &App, target: Entity) -> f32 {
        app.world().get::<Health>(target).unwrap().current()
    }

    fn move_target(app: &mut App, target: Entity, x: f32) {
        app.world_mut()
            .get_mut::<Transform>(target)
            .unwrap()
            .translation
            .x = x;
    }

    #[test]
    fn cooldown_only_advances_in_reach() {
        let (mut app, target, attacker) = app();

        app.advance_by(Duration::from_secs(2));

        assert_eq!(health(&app, target), 10.0);
        assert_eq!(
            app.world()
                .get::<MeleeCooldown>(attacker)
                .unwrap()
                .elapsed(),
            Duration::ZERO
        );

        move_target(&mut app, target, 1.0);
        app.advance_by(Duration::from_millis(900));

        assert_eq!(health(&app, target), 10.0);

        app.advance_by(Duration::from_millis(200));

        assert_eq!(health(&app, target), 9.0);
    }

    #[test]
    fn no_damage_when_out_of_reach_at_the_finish_tick() {
        let (mut app, target, attacker) = app();
        move_target(&mut app, target, 1.0);
        app.advance_by(Duration::from_millis(900));

        move_target(&mut app, target, 5.0);
        app.advance_by(Duration::from_millis(500));

        assert_eq!(health(&app, target), 10.0);
        assert!(app.world().get::<InReach>(attacker).is_none());
    }

    #[test]
    fn damage_comes_from_the_melee_damage_stat() {
        let (mut app, target, attacker) = app();
        app.world_mut()
            .entity_mut(attacker)
            .insert(Stat::<MeleeDamage>::new(2.5));
        move_target(&mut app, target, 1.0);

        app.advance_by(Duration::from_millis(1100));

        assert_eq!(health(&app, target), 7.5);
    }
}
