//! Fleeing: running away from dangerous entities.
//!
//! Owns [`Flee`]. In [`Phase::Override`], after targets and fallback destinations were chosen, an
//! agent with a matching entity closer than its radius drops its `Target` and takes a `MoveTo` away
//! from the danger, clamped to movement's `Bounds`, and is targeting's `Distracted` so no behaviour
//! picks a target for it. Once safe, it drops that destination and the marker so its other
//! behaviours take over again on the next tick.

use bevy::prelude::*;

use crate::mechanics::Phase;
use crate::mechanics::movement::{Bounds, MoveTo};
use crate::mechanics::targeting::{Distracted, Tags, Target, Targets};

/// Runs from entities matching `from` closer than `radius`.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Flee {
    /// What the agent runs from.
    pub from: Targets,
    /// How close a danger must be to flee from it, and how far the agent runs, in world units.
    pub radius: f32,
}

/// Makes agents with [`Flee`] run from danger.
pub struct FleePlugin;

impl Plugin for FleePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, flee.in_set(Phase::Override));
    }
}

fn flee(
    mut commands: Commands,
    bounds: Res<Bounds>,
    agents: Query<(Entity, &Transform, &Flee, Has<Distracted>)>,
    dangers: Query<(Entity, &Tags, &Transform)>,
) {
    for (agent, transform, flee, distracted) in &agents {
        let position = transform.translation.xz();
        let nearest_danger = dangers
            .iter()
            .filter(|(danger, tags, _)| *danger != agent && flee.from.matches(tags))
            .map(|(_, _, danger)| danger.translation.xz())
            .filter(|danger| danger.distance(position) < flee.radius)
            .min_by(|a, b| a.distance(position).total_cmp(&b.distance(position)));

        let Some(danger) = nearest_danger else {
            // shortcut: flee is the only writer of `Distracted`, so it removes it when safe; upgrade
            // to per-writer markers when a second writer (a stun) appears.
            if distracted {
                commands.entity(agent).remove::<(Distracted, MoveTo)>();
            }

            continue;
        };

        let away = (position - danger).normalize_or(Vec2::X);

        commands.entity(agent).remove::<Target>().insert((
            Distracted,
            MoveTo(bounds.clamp(position + away * flee.radius)),
        ));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::mechanics::movement::{Home, MoveSpeed, MovementPlugin, Pursue};
    use crate::mechanics::stat::Stat;
    use crate::testing::TestApp;

    #[test]
    fn flee_drops_the_target_and_wins_over_steering() {
        let mut app = App::headless();
        app.add_plugins((MovementPlugin, FleePlugin))
            .insert_resource(Bounds::square(9.5));
        let goal = app
            .world_mut()
            .spawn(Transform::from_xyz(0.0, 0.0, 1.0))
            .id();
        app.world_mut()
            .spawn((Tags::new(["enemy"]), Transform::from_xyz(0.0, 0.0, 2.0)));
        let fleer = app
            .world_mut()
            .spawn((
                Flee {
                    from: Targets::Only(vec!["enemy".into()]),
                    radius: 3.0,
                },
                Home(Vec2::new(0.0, 1.0)),
                Target(goal),
                Pursue { distance: 0.0 },
                Stat::<MoveSpeed>::new(4.0),
                Transform::default(),
            ))
            .id();

        app.advance_by(Duration::from_millis(250));

        let position = app
            .world()
            .get::<Transform>(fleer)
            .unwrap()
            .translation
            .xz();
        assert!(position.y < -0.5, "{position}");
        assert!(app.world().get::<Target>(fleer).is_none());
    }

    #[test]
    fn flee_destination_stays_in_bounds() {
        let mut app = App::headless();
        app.add_plugins((MovementPlugin, FleePlugin))
            .insert_resource(Bounds::square(9.5));
        app.world_mut()
            .spawn((Tags::new(["enemy"]), Transform::from_xyz(0.0, 0.0, 7.0)));
        let fleer = app
            .world_mut()
            .spawn((
                Flee {
                    from: Targets::Anyone,
                    radius: 3.0,
                },
                Transform::from_xyz(0.0, 0.0, 8.0),
            ))
            .id();

        app.update();

        assert_eq!(
            app.world().get::<MoveTo>(fleer),
            Some(&MoveTo(Vec2::new(0.0, 9.5)))
        );
    }
}
