//! Harvesting: picking ripe entities for the items they give.
//!
//! Owns [`Harvestable`], [`Harvester`], [`Harvesting`], [`AutoHarvest`] and the
//! [`Harvested`] message. Depends on growth's [`Growth`] and [`Ripe`] and on targeting's [`Target`].
//!
//! - [`Phase::Choose`]: an [`AutoHarvest`] harvester without a target, and not targeting's
//!   [`Distracted`], takes the nearest ripe harvestable no other harvester targets. When a
//!   harvestable stops being ripe, harvesters targeting it drop it; other targets are left alone.
//! - [`Phase::Sense`]: [`Harvesting`] with a one-shot timer while the target is ripe and within reach.
//! - The timer exists only while harvesting; interruption removes it and discards its progress.
//! - [`Phase::React`]: when the work finishes and the target is still ripe, its growth restarts,
//!   [`Ripe`] is removed and [`Harvested`] is written. Checking the growth itself means two harvesters
//!   finishing on the same tick collect once.

use std::time::Duration;

use bevy::prelude::*;

use crate::mechanics::Phase;
use crate::mechanics::growth::{Growth, Ripe};
use crate::mechanics::targeting::{Distracted, Target, TargetedBy};
use crate::mechanics::timer::{TimerFinished, TimerPlugin};

/// Slack on harvest reach for float error once a harvester stopped at its reach, in world units.
const REACH_TOLERANCE: f32 = 0.01;

/// What one harvest gives.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Harvestable {
    /// Item gained.
    pub item: String,
    /// Items gained per harvest.
    pub amount: u32,
}

/// Harvests its ripe `Target`.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Harvester {
    /// How close the harvester must be to its target, in world units.
    pub reach: f32,
    /// Time spent harvesting once in reach.
    pub duration: Duration,
}

/// The harvester is at its ripe target and working.
#[derive(Component, Debug, Clone, Deref, DerefMut)]
#[component(storage = "SparseSet")]
pub struct Harvesting(pub Timer);

impl Harvesting {
    /// Starts a one-shot harvest timer.
    pub fn new(duration: Duration) -> Self {
        Self(Timer::new(duration, TimerMode::Once))
    }
}

/// The harvester picks ripe targets on its own.
#[derive(Component, Debug, Default)]
pub struct AutoHarvest;

/// `harvester` picked `amount` of `item`.
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub struct Harvested {
    /// Who harvested.
    pub harvester: Entity,
    /// Item gained.
    pub item: String,
    /// Items gained.
    pub amount: u32,
}

/// Runs harvesting.
pub struct HarvestPlugin;

impl Plugin for HarvestPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(TimerPlugin::<Harvesting>::default())
            .add_message::<Harvested>()
            .add_observer(drop_unripe_targets)
            .add_observer(drop_harvest_progress_without_target)
            .add_systems(
                FixedUpdate,
                (
                    choose_harvests.in_set(Phase::Choose),
                    sense_harvesting.in_set(Phase::Sense),
                    harvest.in_set(Phase::React),
                ),
            );
    }
}

fn choose_harvests(
    mut commands: Commands,
    harvesters: Query<
        (Entity, &Transform),
        (
            With<AutoHarvest>,
            With<Harvester>,
            Without<Target>,
            Without<Distracted>,
        ),
    >,
    is_harvester: Query<(), With<Harvester>>,
    ripe: Query<(Entity, &Transform, Option<&TargetedBy>), (With<Harvestable>, With<Ripe>)>,
    mut claimed: Local<Vec<Entity>>,
) {
    claimed.clear();

    for (harvester, transform) in &harvesters {
        let position = transform.translation.xz();
        let nearest = ripe
            .iter()
            .filter(|(harvestable, _, targeted_by)| {
                let taken = targeted_by.is_some_and(|targeted_by| {
                    targeted_by
                        .iter()
                        .any(|source| is_harvester.contains(source))
                });

                !taken && !claimed.contains(harvestable)
            })
            .min_by(|(_, a, _), (_, b, _)| {
                let a = a.translation.xz().distance(position);
                let b = b.translation.xz().distance(position);

                a.total_cmp(&b)
            });

        if let Some((harvestable, _, _)) = nearest {
            claimed.push(harvestable);
            commands.entity(harvester).insert(Target(harvestable));
        }
    }
}

fn drop_unripe_targets(
    unripe: On<Remove<Ripe>>,
    harvestables: Query<&TargetedBy, With<Harvestable>>,
    harvesters: Query<(), With<Harvester>>,
    mut commands: Commands,
) {
    let Ok(targeted_by) = harvestables.get(unripe.entity) else {
        return;
    };

    for harvester in targeted_by
        .iter()
        .filter(|source| harvesters.contains(*source))
    {
        commands.entity(harvester).try_remove::<Target>();
    }
}

fn drop_harvest_progress_without_target(
    removed: On<Remove<Target>>,
    harvesters: Query<(), With<Harvester>>,
    mut commands: Commands,
) {
    if harvesters.contains(removed.entity) {
        commands.entity(removed.entity).try_remove::<Harvesting>();
    }
}

fn sense_harvesting(
    mut commands: Commands,
    harvesters: Query<(
        Entity,
        &Transform,
        &Harvester,
        Option<&Target>,
        Has<Harvesting>,
    )>,
    ripe: Query<&Transform, (With<Harvestable>, With<Ripe>)>,
) {
    for (entity, transform, harvester, target, harvesting) in &harvesters {
        let reaches = target
            .and_then(|target| ripe.get(target.0).ok())
            .is_some_and(|harvestable| {
                transform
                    .translation
                    .xz()
                    .distance(harvestable.translation.xz())
                    <= harvester.reach + REACH_TOLERANCE
            });

        if reaches && !harvesting {
            commands
                .entity(entity)
                .insert(Harvesting::new(harvester.duration));
        } else if !reaches && harvesting {
            commands.entity(entity).remove::<Harvesting>();
        }
    }
}

fn harvest(
    mut commands: Commands,
    mut finished: MessageReader<TimerFinished<Harvesting>>,
    harvesters: Query<&Target, With<Harvesting>>,
    mut harvestables: Query<(&mut Growth, &Harvestable)>,
    mut harvested: MessageWriter<Harvested>,
) {
    for work in finished.read() {
        let Ok(target) = harvesters.get(work.entity) else {
            continue;
        };

        let harvestable = target.0;

        commands
            .entity(work.entity)
            .remove::<(Target, Harvesting)>();

        let Ok((mut growth, yields)) = harvestables.get_mut(harvestable) else {
            continue;
        };

        if !growth.is_ripe() {
            continue;
        }

        growth.reset();
        commands.entity(harvestable).try_remove::<Ripe>();
        harvested.write(Harvested {
            harvester: work.entity,
            item: yields.item.clone(),
            amount: yields.amount,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mechanics::growth::GrowthPlugin;
    use crate::testing::{STEP, TestApp};

    #[derive(Resource, Default)]
    struct Collected(Vec<Harvested>);

    fn collect(mut harvested: MessageReader<Harvested>, mut collected: ResMut<Collected>) {
        collected.0.extend(harvested.read().cloned());
    }

    fn app() -> App {
        let mut app = App::headless();
        app.add_plugins((GrowthPlugin, HarvestPlugin))
            .init_resource::<Collected>()
            .add_systems(FixedUpdate, collect.in_set(Phase::Resolve));

        app
    }

    fn spawn_harvestable(app: &mut App, growth_time: Duration, x: f32) -> Entity {
        app.world_mut()
            .spawn((
                Growth::new(growth_time),
                Harvestable {
                    item: "a".into(),
                    amount: 1,
                },
                Transform::from_xyz(x, 0.0, 0.0),
            ))
            .id()
    }

    fn harvester(app: &mut App, work: Duration, x: f32) -> Entity {
        app.world_mut()
            .spawn((
                Harvester {
                    reach: 0.6,
                    duration: work,
                },
                Transform::from_xyz(x, 0.0, 0.0),
            ))
            .id()
    }

    fn collected(app: &App) -> usize {
        app.world().resource::<Collected>().0.len()
    }

    fn target_of(app: &App, entity: Entity) -> Option<Entity> {
        app.world().get::<Target>(entity).map(|target| target.0)
    }

    #[test]
    fn harvesters_do_not_share_a_target_even_when_choosing_in_the_same_pass() {
        let mut app = app();
        let harvestable = spawn_harvestable(&mut app, STEP, 0.0);
        let first = harvester(&mut app, Duration::from_secs(5), 1.0);
        let second = harvester(&mut app, Duration::from_secs(5), -1.0);
        app.world_mut().entity_mut(first).insert(AutoHarvest);
        app.world_mut().entity_mut(second).insert(AutoHarvest);

        app.advance_by(STEP * 3);

        let targets = [target_of(&app, first), target_of(&app, second)];
        assert_eq!(targets.iter().flatten().count(), 1, "{targets:?}");
        assert!(targets.contains(&Some(harvestable)));
    }

    #[test]
    fn distracted_harvesters_choose_nothing() {
        let mut app = app();
        let harvestable = spawn_harvestable(&mut app, STEP, 0.0);
        let harvester = harvester(&mut app, Duration::from_secs(5), 1.0);
        app.world_mut()
            .entity_mut(harvester)
            .insert((AutoHarvest, Distracted));

        app.advance_by(STEP * 3);
        assert_eq!(target_of(&app, harvester), None);

        app.world_mut().entity_mut(harvester).remove::<Distracted>();
        app.update();
        assert_eq!(target_of(&app, harvester), Some(harvestable));
    }

    #[test]
    fn two_harvesters_finishing_on_the_same_tick_collect_once() {
        let mut app = app();
        let harvestable = spawn_harvestable(&mut app, STEP, 0.0);

        for x in [0.5, -0.5] {
            let harvester = harvester(&mut app, Duration::from_secs(1), x);
            app.world_mut()
                .entity_mut(harvester)
                .insert(Target(harvestable));
        }

        app.advance_by(Duration::from_millis(1100));

        assert_eq!(collected(&app), 1);
    }

    #[test]
    fn crop_ripening_this_tick_is_harvested_this_tick() {
        let mut app = app();
        let harvestable = spawn_harvestable(&mut app, STEP, 0.0);
        let harvester = harvester(&mut app, STEP, 0.5);
        app.world_mut()
            .entity_mut(harvester)
            .insert(Target(harvestable));

        app.update();

        assert_eq!(collected(&app), 1);
    }

    #[test]
    fn harvest_timer_exists_only_while_in_reach() {
        let mut app = app();
        let harvestable = spawn_harvestable(&mut app, Duration::from_secs(10), 0.0);
        app.world_mut()
            .get_mut::<Growth>(harvestable)
            .unwrap()
            .advance(Duration::from_secs(10));
        let harvester = app
            .world_mut()
            .spawn((
                Harvester {
                    reach: 0.6,
                    duration: Duration::from_secs(2),
                },
                Target(harvestable),
                Transform::from_xyz(3.0, 0.0, 0.0),
            ))
            .id();

        app.advance_by(Duration::from_millis(500));

        assert!(app.world().get::<Harvesting>(harvester).is_none());

        app.world_mut()
            .get_mut::<Transform>(harvester)
            .unwrap()
            .translation
            .x = 0.5;
        app.advance_by(Duration::from_millis(500));

        let harvesting = app.world().get::<Harvesting>(harvester).unwrap();
        assert!(harvesting.elapsed() > Duration::ZERO);
        assert_eq!(collected(&app), 0);
    }

    #[test]
    fn changing_targets_restarts_harvest_progress() {
        let mut app = app();
        let first = spawn_harvestable(&mut app, Duration::ZERO, 0.0);
        let second = spawn_harvestable(&mut app, Duration::ZERO, 0.5);
        let harvester = harvester(&mut app, Duration::from_secs(1), 0.25);
        app.world_mut()
            .entity_mut(harvester)
            .insert((Target(first), AutoHarvest));

        app.advance_by(Duration::from_millis(500));
        assert!(app.world().get::<Harvesting>(harvester).is_some());

        app.world_mut().despawn(first);
        app.update();

        assert_eq!(target_of(&app, harvester), Some(second));
        assert!(app.world().get::<Harvesting>(harvester).unwrap().elapsed() <= STEP);

        app.advance_by(Duration::from_millis(600));
        assert_eq!(collected(&app), 0);

        app.advance_by(Duration::from_millis(500));
        assert_eq!(collected(&app), 1);
    }

    #[test]
    fn harvest_resets_growth_removes_ripe_and_the_target() {
        let mut app = app();
        let harvestable = spawn_harvestable(&mut app, Duration::from_secs(10), 0.0);
        let harvester = harvester(&mut app, Duration::from_secs(1), 0.5);
        app.world_mut()
            .get_mut::<Growth>(harvestable)
            .unwrap()
            .advance(Duration::from_secs(10));
        app.world_mut()
            .entity_mut(harvester)
            .insert((Target(harvestable), AutoHarvest));

        app.advance_by(Duration::from_millis(1100));

        assert_eq!(
            app.world().resource::<Collected>().0[0].harvester,
            harvester
        );
        assert!(app.world().get::<Ripe>(harvestable).is_none());
        assert!(app.world().get::<Growth>(harvestable).unwrap().progress() < 0.1);
        assert_eq!(target_of(&app, harvester), None);
    }

    #[test]
    fn harvester_drops_a_crop_that_is_no_longer_ripe_but_keeps_other_targets() {
        let mut app = app();
        let harvestable = spawn_harvestable(&mut app, STEP, 0.0);
        let enemy = app.world_mut().spawn(Transform::default()).id();
        let late = harvester(&mut app, Duration::from_secs(5), 3.0);
        let fighter = harvester(&mut app, Duration::from_secs(5), 3.0);
        app.world_mut().entity_mut(late).insert(Target(harvestable));
        app.world_mut().entity_mut(fighter).insert(Target(enemy));
        app.update();

        app.world_mut()
            .get_mut::<Growth>(harvestable)
            .unwrap()
            .reset();
        app.world_mut().entity_mut(harvestable).remove::<Ripe>();

        assert_eq!(target_of(&app, late), None);
        assert_eq!(target_of(&app, fighter), Some(enemy));
    }
}
