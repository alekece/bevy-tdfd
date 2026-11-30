//! Guarding: agents held inside an area around their home.
//!
//! Owns [`Guard`], which requires movement's [`Home`]: a guard walks home when it has nothing else to
//! do, like any entity with a home. In [`Phase::Constrain`], after movement, a guard is held inside
//! its [`GuardArea`]. Placement rules use [`GuardArea::overlaps`]. Showing the area is presentation's
//! job.

use bevy::prelude::*;

use crate::mechanics::Phase;
use crate::mechanics::movement::Home;

/// Stays within `radius` world units of its [`Home`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Home)]
pub struct Guard {
    /// Radius of the guarded area, in world units.
    pub radius: f32,
}

impl Guard {
    /// The area this guard holds when its home is `home`.
    pub fn area(&self, home: Vec2) -> GuardArea {
        GuardArea {
            center: home,
            radius: self.radius,
        }
    }
}

/// A disc on the ground plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuardArea {
    /// Center of the area, on the ground plane.
    pub center: Vec2,
    /// Radius of the area, in world units.
    pub radius: f32,
}

impl GuardArea {
    /// Whether the two areas overlap. Touching areas do not overlap.
    pub fn overlaps(&self, other: GuardArea) -> bool {
        self.center.distance(other.center) < self.radius + other.radius
    }

    /// The point inside the area closest to `position`.
    pub fn clamp(&self, position: Vec2) -> Vec2 {
        let offset = position - self.center;

        if offset.length() <= self.radius {
            return position;
        }

        self.center + offset.normalize() * self.radius
    }
}

/// Holds guards inside their area.
pub struct GuardPlugin;

impl Plugin for GuardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, stay_in_area.in_set(Phase::Constrain));
    }
}

fn stay_in_area(mut guards: Query<(&Guard, &Home, &mut Transform)>) {
    for (guard, home, mut transform) in &mut guards {
        let position = transform.translation.xz();
        let clamped = guard.area(home.0).clamp(position);

        if clamped != position {
            transform.translation.x = clamped.x;
            transform.translation.z = clamped.y;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::mechanics::movement::{MoveSpeed, MovementPlugin, Pursue};
    use crate::mechanics::stat::Stat;
    use crate::mechanics::targeting::Target;
    use crate::testing::TestApp;

    const HOME_REACH: f32 = 0.05;

    fn area(x: f32, radius: f32) -> GuardArea {
        GuardArea {
            center: Vec2::new(x, 0.0),
            radius,
        }
    }

    #[test]
    fn touching_areas_do_not_overlap() {
        assert!(!area(0.0, 3.0).overlaps(area(6.0, 3.0)));
        assert!(area(0.0, 3.0).overlaps(area(5.9, 3.0)));
        assert!(!area(0.0, 3.0).overlaps(area(4.0, 1.0)));
    }

    #[test]
    fn guard_leash_holds_after_movement_and_guard_returns_home() {
        let mut app = App::headless();
        app.add_plugins((MovementPlugin, GuardPlugin));
        let target = app
            .world_mut()
            .spawn(Transform::from_xyz(8.0, 0.0, 0.0))
            .id();
        let agent = app
            .world_mut()
            .spawn((
                Guard { radius: 3.0 },
                Stat::<MoveSpeed>::new(4.0),
                Target(target),
                Pursue { distance: 0.5 },
                Transform::default(),
            ))
            .id();

        app.advance_by(Duration::from_secs(2));

        let position = app
            .world()
            .get::<Transform>(agent)
            .unwrap()
            .translation
            .xz();
        assert!((position.length() - 3.0).abs() < 0.01, "{position}");

        app.world_mut().despawn(target);
        app.advance_by(Duration::from_secs(2));

        let position = app
            .world()
            .get::<Transform>(agent)
            .unwrap()
            .translation
            .xz();
        assert!(position.length() <= HOME_REACH, "{position}");
    }
}
