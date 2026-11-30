//! Movement on the ground plane.
//!
//! Owns [`Stat<MoveSpeed>`](MoveSpeed), the destinations [`MoveTo`] and [`Pursue`], and the
//! fallback destinations [`FollowPath`] (along [`PathWaypoints`]) and [`Home`]. In [`Phase::Steer`],
//! an entity without [`MoveTo`] gets its next waypoint or its way home; in [`Phase::Move`], an entity
//! pursuing its `Target` walks to it, otherwise it walks to its [`MoveTo`], which is removed on
//! arrival. Pursuit wins, so a fallback destination never hides a target. [`Bounds`] is the playable
//! area other mechanics clamp destinations to.

use bevy::prelude::*;

use crate::mechanics::Phase;
use crate::mechanics::stat::{Stat, StatPlugin};
use crate::mechanics::targeting::Target;

/// How close a path follower gets to a waypoint before heading to the next one, in world units.
const WAYPOINT_REACH: f32 = 0.65;

/// How far from home an entity still counts as home, in world units.
const HOME_REACH: f32 = 0.05;

/// Walking speed, in world units per second, as the marker of a [`Stat`].
pub struct MoveSpeed;

/// Walks to a point on the ground; removed on arrival.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[component(storage = "SparseSet")]
pub struct MoveTo(pub Vec2);

/// Walks to the entity's `Target` and stops `distance` world units from it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Pursue {
    /// How far from the target to stop, in world units.
    pub distance: f32,
}

/// Where an entity goes back to when it has nothing else to do, on the ground plane.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct Home(pub Vec2);

/// Walks the level path, waypoint by waypoint, whenever it has nothing else to do.
#[derive(Component, Debug, Clone, Copy)]
pub struct FollowPath {
    /// Index of the waypoint the agent walks to.
    pub next: usize,
}

impl Default for FollowPath {
    /// Starts towards the second waypoint, as followers appear at the first one.
    fn default() -> Self {
        Self { next: 1 }
    }
}

/// The waypoints path followers walk, in order, on the ground plane.
#[derive(Resource, Debug, Clone, Default)]
pub struct PathWaypoints(pub Vec<Vec2>);

/// The playable area on the ground plane; unbounded by default.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct Bounds(pub Rect);

impl Bounds {
    /// A square area of `half_size` world units around the origin.
    pub fn square(half_size: f32) -> Self {
        Self(Rect::from_center_half_size(
            Vec2::ZERO,
            Vec2::splat(half_size),
        ))
    }

    /// Whether `point` is a finite point inside the area.
    pub fn contains(&self, point: Vec2) -> bool {
        point.is_finite() && self.0.contains(point)
    }

    /// The point inside the area closest to `point`.
    pub fn clamp(&self, point: Vec2) -> Vec2 {
        point.clamp(self.0.min, self.0.max)
    }
}

impl Default for Bounds {
    fn default() -> Self {
        Self(Rect {
            min: Vec2::NEG_INFINITY,
            max: Vec2::INFINITY,
        })
    }
}

/// Converts a point of the ground plane to the world.
pub trait GroundPosition {
    /// The world position of this ground point, at height zero.
    fn on_ground(self) -> Vec3;
}

impl GroundPosition for Vec2 {
    fn on_ground(self) -> Vec3 {
        Vec3::new(self.x, 0.0, self.y)
    }
}

/// Moves a walker on the ground plane.
pub trait GroundMovement {
    /// Moves at most `max_distance` towards `target`, facing it, and stops `stop_distance` away from it.
    /// Returns whether the walker is within `stop_distance` of the target.
    fn move_towards(&mut self, target: Vec2, max_distance: f32, stop_distance: f32) -> bool;
}

impl GroundMovement for Transform {
    fn move_towards(&mut self, target: Vec2, max_distance: f32, stop_distance: f32) -> bool {
        let position = self.translation.xz();
        let remaining = position.distance(target) - stop_distance;

        if remaining <= 0.0 {
            return true;
        }

        let direction = (target - position).normalize();
        let step = direction * remaining.min(max_distance);

        self.translation += step.on_ground();
        self.look_to(direction.on_ground(), Vec3::Y);

        remaining <= max_distance
    }
}

/// Moves entities with a [`Stat<MoveSpeed>`](MoveSpeed) and gives them fallback destinations.
pub struct MovementPlugin;

impl Plugin for MovementPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(StatPlugin::<MoveSpeed>::default())
            .init_resource::<PathWaypoints>()
            .init_resource::<Bounds>()
            .add_systems(
                FixedUpdate,
                (
                    (follow_path, return_home).in_set(Phase::Steer),
                    move_agents.in_set(Phase::Move),
                ),
            );
    }
}

fn follow_path(
    mut commands: Commands,
    waypoints: Res<PathWaypoints>,
    mut followers: Query<(Entity, &Transform, &mut FollowPath), Without<MoveTo>>,
) {
    for (follower, transform, mut path) in &mut followers {
        let position = transform.translation.xz();

        while let Some(waypoint) = waypoints.0.get(path.next)
            && position.distance(*waypoint) <= WAYPOINT_REACH
        {
            path.next += 1;
        }

        if let Some(waypoint) = waypoints.0.get(path.next) {
            commands.entity(follower).insert(MoveTo(*waypoint));
        }
    }
}

fn return_home(
    mut commands: Commands,
    homebodies: Query<(Entity, &Transform, &Home), Without<MoveTo>>,
) {
    for (entity, transform, home) in &homebodies {
        if transform.translation.xz().distance(home.0) > HOME_REACH {
            commands.entity(entity).insert(MoveTo(home.0));
        }
    }
}

fn move_agents(
    mut commands: Commands,
    time: Res<Time>,
    walkers: Query<(
        Entity,
        &Stat<MoveSpeed>,
        Option<&MoveTo>,
        Option<&Target>,
        Option<&Pursue>,
    )>,
    mut transforms: Query<&mut Transform>,
) {
    for (walker, speed, move_to, target, pursue) in &walkers {
        let step = speed.value() * time.delta_secs();
        let pursued = target.zip(pursue).and_then(|(target, pursue)| {
            transforms
                .get(target.0)
                .ok()
                .map(|transform| (transform.translation.xz(), pursue.distance))
        });

        let Ok(mut transform) = transforms.get_mut(walker) else {
            continue;
        };

        if let Some((destination, distance)) = pursued {
            transform.move_towards(destination, step, distance);

            continue;
        }

        let Some(MoveTo(destination)) = move_to else {
            continue;
        };

        if transform.move_towards(*destination, step, 0.0) {
            commands.entity(walker).try_remove::<MoveTo>();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::testing::TestApp;

    fn app() -> App {
        let mut app = App::headless();
        app.add_plugins(MovementPlugin);

        app
    }

    fn position(app: &App, entity: Entity) -> Vec2 {
        app.world()
            .get::<Transform>(entity)
            .unwrap()
            .translation
            .xz()
    }

    #[test]
    fn follower_walks_waypoints_then_stops() {
        let mut app = app();
        app.insert_resource(PathWaypoints(vec![
            Vec2::ZERO,
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 2.0),
        ]));
        let follower = app
            .world_mut()
            .spawn((
                Stat::<MoveSpeed>::new(4.0),
                FollowPath::default(),
                Transform::default(),
            ))
            .id();

        app.advance_by(Duration::from_millis(600));

        let at = position(&app, follower);
        assert!(at.x > 1.0 && at.y > 0.0, "{at}");

        app.advance_by(Duration::from_secs(2));

        assert!(position(&app, follower).distance(Vec2::new(2.0, 2.0)) <= WAYPOINT_REACH);
        assert!(app.world().get::<MoveTo>(follower).is_none());
    }

    #[test]
    fn pursuit_wins_over_move_to() {
        let mut app = app();
        let target = app
            .world_mut()
            .spawn(Transform::from_xyz(-5.0, 0.0, 0.0))
            .id();
        let walker = app
            .world_mut()
            .spawn((
                Stat::<MoveSpeed>::new(4.0),
                MoveTo(Vec2::new(5.0, 0.0)),
                Target(target),
                Pursue { distance: 1.0 },
                Transform::default(),
            ))
            .id();

        app.advance_by(Duration::from_secs(2));

        assert!((position(&app, walker).x + 4.0).abs() < 0.01);

        app.world_mut().despawn(target);
        app.advance_by(Duration::from_secs(3));

        assert!(position(&app, walker).distance(Vec2::new(5.0, 0.0)) < 0.01);
        assert!(app.world().get::<MoveTo>(walker).is_none());
    }

    #[test]
    fn home_is_the_fallback_destination() {
        let mut app = app();
        let walker = app
            .world_mut()
            .spawn((
                Stat::<MoveSpeed>::new(4.0),
                Home(Vec2::new(0.0, 3.0)),
                Transform::default(),
            ))
            .id();

        app.advance_by(Duration::from_secs(1));

        assert!(position(&app, walker).distance(Vec2::new(0.0, 3.0)) <= HOME_REACH);

        app.world_mut()
            .entity_mut(walker)
            .insert(MoveTo(Vec2::new(4.0, 3.0)));
        app.advance_by(Duration::from_millis(500));

        assert!(position(&app, walker).x > 1.5);

        app.advance_by(Duration::from_secs(2));

        assert!(position(&app, walker).distance(Vec2::new(0.0, 3.0)) <= HOME_REACH);
    }

    #[test]
    fn bounds_contain_finite_points_and_clamp() {
        let bounds = Bounds::square(2.0);

        assert!(bounds.contains(Vec2::new(2.0, -2.0)));
        assert!(!bounds.contains(Vec2::new(2.1, 0.0)));
        assert!(!bounds.contains(Vec2::NAN));
        assert_eq!(bounds.clamp(Vec2::new(5.0, -1.0)), Vec2::new(2.0, -1.0));
        assert!(Bounds::default().contains(Vec2::new(1e6, -1e6)));
    }
}
