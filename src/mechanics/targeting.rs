//! Targeting: who an agent goes after.
//!
//! Owns [`Tags`] (what an entity is), [`Targets`] (what an agent goes after), [`Sight`] and
//! [`SightAnchor`] (how far and from where it looks), the [`Target`] relationship and the
//! [`Distracted`] marker: an agent does not choose targets while distracted. In
//! [`Phase::Choose`], an agent keeps a target that still matches and is in sight, otherwise takes the
//! nearest match of the highest priority in sight, otherwise drops the target it chose. A target set
//! by another behaviour that this agent's [`Targets`] does not match is left alone. Despawning a
//! target removes [`Target`] from everyone pointing at it. Choosing does nothing else: walking to the
//! target is movement's `Pursue`, hitting it is melee.

use bevy::prelude::*;
use serde::Deserialize;

use crate::mechanics::Phase;

/// Labels that describe what an entity is, for [`Targets`] to match.
#[derive(Component, Debug, Clone, PartialEq, Eq, Default)]
pub struct Tags(pub Vec<String>);

impl Tags {
    /// Tags from a list of labels.
    pub fn new(tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self(tags.into_iter().map(Into::into).collect())
    }

    /// Whether `tag` is one of the labels.
    pub fn contains(&self, tag: &str) -> bool {
        self.0.iter().any(|candidate| candidate == tag)
    }
}

/// Which tagged entities an agent goes after.
#[derive(Component, Debug, Clone, PartialEq, Eq, Deserialize)]
pub enum Targets {
    /// Every tagged entity.
    Anyone,
    /// Entities carrying one of these tags. Earlier tags have priority over later ones.
    Only(Vec<String>),
}

impl Targets {
    /// The priority of an entity with `tags`, lower first, or `None` when it is not a target.
    pub fn priority(&self, tags: &Tags) -> Option<usize> {
        match self {
            Targets::Anyone => Some(0),
            Targets::Only(wanted) => wanted.iter().position(|tag| tags.contains(tag)),
        }
    }

    /// Whether an entity with `tags` is a target.
    pub fn matches(&self, tags: &Tags) -> bool {
        self.priority(tags).is_some()
    }
}

/// How far an agent sees targets.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Sight {
    /// Radius of vision, in world units.
    pub radius: f32,
}

impl Sight {
    /// Whether an agent looking from `origin` sees `point`.
    pub fn sees(&self, origin: Vec2, point: Vec2) -> bool {
        origin.distance(point) <= self.radius
    }
}

/// A fixed point on the ground the agent's [`Sight`] is measured from, such as a guarded home.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct SightAnchor(pub Vec2);

/// The entity this one goes after.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[component(storage = "SparseSet")]
#[relationship(relationship_target = TargetedBy)]
pub struct Target(pub Entity);

/// The entities targeting this one.
#[derive(Component, Debug, Default)]
#[relationship_target(relationship = Target)]
pub struct TargetedBy(Vec<Entity>);

/// The agent is busy with something more urgent and does not choose targets, by any behaviour.
#[derive(Component, Debug)]
#[component(storage = "SparseSet")]
pub struct Distracted;

/// Picks targets for agents with [`Targets`] and [`Sight`].
pub struct TargetingPlugin;

impl Plugin for TargetingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(FixedUpdate, choose_targets.in_set(Phase::Choose));
    }
}

fn choose_targets(
    mut commands: Commands,
    agents: Query<
        (
            Entity,
            &Transform,
            &Targets,
            &Sight,
            Option<&SightAnchor>,
            Option<&Target>,
        ),
        Without<Distracted>,
    >,
    candidates: Query<(Entity, &Transform, &Tags)>,
) {
    for (agent, transform, targets, sight, anchor, current) in &agents {
        let position = transform.translation.xz();
        let origin = anchor.map_or(position, |anchor| anchor.0);
        let current_matches = current.and_then(|current| {
            candidates
                .get(current.0)
                .ok()
                .filter(|(_, _, tags)| targets.matches(tags))
        });

        if let Some((_, current_transform, _)) = current_matches
            && sight.sees(origin, current_transform.translation.xz())
        {
            continue;
        }

        let best = candidates
            .iter()
            .filter(|(candidate, candidate_transform, _)| {
                *candidate != agent && sight.sees(origin, candidate_transform.translation.xz())
            })
            .filter_map(|(candidate, candidate_transform, tags)| {
                let distance = candidate_transform.translation.xz().distance(position);

                targets
                    .priority(tags)
                    .map(|priority| (candidate, priority, distance))
            })
            .min_by(|(_, a_priority, a_distance), (_, b_priority, b_distance)| {
                a_priority
                    .cmp(b_priority)
                    .then(a_distance.total_cmp(b_distance))
            });

        match best {
            Some((target, _, _)) if current.map(|current| current.0) != Some(target) => {
                commands.entity(agent).insert(Target(target));
            }
            Some(_) => {}
            None if current_matches.is_some() => {
                commands.entity(agent).try_remove::<Target>();
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestApp;

    fn targeting_app() -> App {
        let mut app = App::headless();
        app.add_plugins(TargetingPlugin);

        app
    }

    fn spawn_tagged(app: &mut App, tags: &[&str], position: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                Tags::new(tags.iter().copied()),
                Transform::from_xyz(position.x, 0.0, position.y),
            ))
            .id()
    }

    fn spawn_agent(app: &mut App, targets: Targets, radius: f32, position: Vec2) -> Entity {
        app.world_mut()
            .spawn((
                targets,
                Sight { radius },
                Tags::new(["agent"]),
                Transform::from_xyz(position.x, 0.0, position.y),
            ))
            .id()
    }

    fn only(tags: &[&str]) -> Targets {
        Targets::Only(tags.iter().map(|tag| (*tag).to_owned()).collect())
    }

    fn target_of(app: &App, agent: Entity) -> Option<Entity> {
        app.world().get::<Target>(agent).map(|target| target.0)
    }

    #[test]
    fn only_targets_match_in_tag_priority_order() {
        let mut app = targeting_app();
        spawn_tagged(&mut app, &["c"], Vec2::new(0.3, 0.0));
        let near_b = spawn_tagged(&mut app, &["b"], Vec2::new(0.5, 0.0));
        let far_a = spawn_tagged(&mut app, &["a"], Vec2::new(2.5, 0.0));
        let agent = spawn_agent(&mut app, only(&["a", "b"]), 3.0, Vec2::ZERO);

        app.update();
        assert_eq!(target_of(&app, agent), Some(far_a));

        app.world_mut().despawn(far_a);
        app.update();
        assert_eq!(target_of(&app, agent), Some(near_b));
    }

    #[test]
    fn anyone_targets_never_self() {
        let mut app = targeting_app();
        let agent = spawn_agent(&mut app, Targets::Anyone, 3.0, Vec2::ZERO);

        app.update();
        assert_eq!(target_of(&app, agent), None);

        let other = spawn_tagged(&mut app, &["anything"], Vec2::new(1.0, 0.0));
        app.update();
        assert_eq!(target_of(&app, agent), Some(other));
    }

    #[test]
    fn locked_target_is_kept_while_in_sight() {
        let mut app = targeting_app();
        let first = spawn_tagged(&mut app, &["a"], Vec2::new(2.0, 0.0));
        let agent = spawn_agent(&mut app, only(&["a"]), 3.0, Vec2::ZERO);
        app.update();
        assert_eq!(target_of(&app, agent), Some(first));

        let nearer = spawn_tagged(&mut app, &["a"], Vec2::new(0.5, 0.0));
        app.update();
        assert_eq!(target_of(&app, agent), Some(first));

        app.world_mut()
            .get_mut::<Transform>(first)
            .unwrap()
            .translation
            .x = 5.0;
        app.update();
        assert_eq!(target_of(&app, agent), Some(nearer));
    }

    #[test]
    fn despawned_target_removes_target() {
        let mut app = targeting_app();
        let target = spawn_tagged(&mut app, &["a"], Vec2::new(1.0, 0.0));
        let agent = spawn_agent(&mut app, only(&["a"]), 3.0, Vec2::ZERO);
        app.update();
        assert_eq!(target_of(&app, agent), Some(target));

        app.world_mut().despawn(target);

        assert_eq!(target_of(&app, agent), None);
    }

    #[test]
    fn target_out_of_sight_is_dropped() {
        let mut app = targeting_app();
        let target = spawn_tagged(&mut app, &["a"], Vec2::new(1.0, 0.0));
        let agent = spawn_agent(&mut app, only(&["a"]), 3.0, Vec2::ZERO);
        app.update();

        app.world_mut()
            .get_mut::<Transform>(target)
            .unwrap()
            .translation
            .x = 5.0;
        app.update();

        assert_eq!(target_of(&app, agent), None);
    }

    #[test]
    fn distracted_agents_do_not_choose_targets() {
        let mut app = targeting_app();
        let enemy = spawn_tagged(&mut app, &["enemy"], Vec2::new(1.0, 0.0));
        let agent = spawn_agent(&mut app, only(&["enemy"]), 3.0, Vec2::ZERO);
        app.world_mut().entity_mut(agent).insert(Distracted);

        app.update();
        assert_eq!(target_of(&app, agent), None);

        app.world_mut().entity_mut(agent).remove::<Distracted>();
        app.update();
        assert_eq!(target_of(&app, agent), Some(enemy));
    }

    #[test]
    fn target_set_by_another_behaviour_is_left_alone() {
        let mut app = targeting_app();
        let other = spawn_tagged(&mut app, &["other"], Vec2::new(1.0, 0.0));
        let agent = spawn_agent(&mut app, only(&["enemy"]), 3.0, Vec2::ZERO);
        app.world_mut().entity_mut(agent).insert(Target(other));

        app.update();
        assert_eq!(target_of(&app, agent), Some(other));

        let enemy = spawn_tagged(&mut app, &["enemy"], Vec2::new(2.0, 0.0));
        app.update();
        assert_eq!(target_of(&app, agent), Some(enemy));
    }

    #[test]
    fn choosing_a_target_does_not_move_the_agent() {
        let mut app = targeting_app();
        spawn_tagged(&mut app, &["a"], Vec2::new(1.0, 0.0));
        let agent = spawn_agent(&mut app, only(&["a"]), 3.0, Vec2::ZERO);

        for _ in 0..10 {
            app.update();
        }

        assert!(target_of(&app, agent).is_some());
        assert_eq!(
            app.world().get::<Transform>(agent).unwrap().translation,
            Vec3::ZERO
        );
    }

    #[test]
    fn anchor_limits_sight_to_area() {
        let mut app = targeting_app();
        let near_agent = spawn_tagged(&mut app, &["a"], Vec2::new(1.0, 0.0));
        let near_anchor = spawn_tagged(&mut app, &["a"], Vec2::new(9.0, 0.0));
        let agent = spawn_agent(&mut app, only(&["a"]), 2.0, Vec2::ZERO);
        app.world_mut()
            .entity_mut(agent)
            .insert(SightAnchor(Vec2::new(10.0, 0.0)));

        app.update();

        assert_eq!(target_of(&app, agent), Some(near_anchor));
        assert_ne!(target_of(&app, agent), Some(near_agent));
    }

    #[test]
    fn priority_follows_the_order_of_only() {
        let targets = only(&["a", "b"]);

        assert_eq!(targets.priority(&Tags::new(["b", "a"])), Some(0));
        assert_eq!(targets.priority(&Tags::new(["b"])), Some(1));
        assert_eq!(targets.priority(&Tags::new(["c"])), None);
        assert_eq!(Targets::Anyone.priority(&Tags::default()), Some(0));
    }
}
