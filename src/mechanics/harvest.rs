//! Harvesting: picking ripe entities for the items they give.
//!
//! Owns [`Harvestable`], [`Harvester`], [`HarvestWork`], [`Harvesting`], [`AutoHarvest`] and the
//! [`Harvested`] message. Depends on growth's [`Growth`] and [`Ripe`] and on targeting's [`Target`].
//!
//! - [`Phase::Choose`]: an [`AutoHarvest`] harvester without a target takes the nearest ripe
//!   harvestable no other harvester targets. When a harvestable stops being ripe, harvesters
//!   targeting it drop it; other targets are left alone.
//! - [`Phase::Sense`]: [`Harvesting`] while the target is ripe and within reach.
//! - [`HarvestWork`] advances while harvesting and restarts otherwise.
//! - [`Phase::React`]: when the work finishes and the target is still ripe, its growth restarts,
//!   [`Ripe`] is removed and [`Harvested`] is written. Checking the growth itself means two harvesters
//!   finishing on the same tick collect once.

use std::time::Duration;

use bevy::prelude::*;

use crate::mechanics::Phase;
use crate::mechanics::growth::{Growth, Ripe};
use crate::mechanics::targeting::{Target, TargetedBy};
use crate::mechanics::timer::{TimerFinished, TimerPlugin, WhenIdle};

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
}

/// Time a harvest takes; restarts when the harvester stops harvesting.
#[derive(Component, Debug, Clone, Deref, DerefMut)]
pub struct HarvestWork(pub Timer);

impl HarvestWork {
    /// A harvest taking `duration`.
    pub fn new(duration: Duration) -> Self {
        Self(Timer::new(duration, TimerMode::Once))
    }
}

/// The harvester is at its ripe target and working.
#[derive(Component, Debug)]
#[component(storage = "SparseSet")]
pub struct Harvesting;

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
        app.add_plugins(
            TimerPlugin::<HarvestWork>::default()
                .active_when::<With<Harvesting>>()
                .when_idle(WhenIdle::Reset),
        )
        .add_message::<Harvested>()
        .add_observer(drop_unripe_targets)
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
    harvesters: Query<(Entity, &Transform), (With<AutoHarvest>, With<Harvester>, Without<Target>)>,
    is_harvester: Query<(), With<Harvester>>,
    ripe: Query<(Entity, &Transform, Option<&TargetedBy>), (With<Harvestable>, With<Ripe>)>,
    mut claimed: Local<Vec<Entity>>,
) {
    claimed.clear();

    for (harvester, transform) in &harvesters {
        let position = transform.translation.xz();
        let nearest = ripe
            .iter()
            .filter(|(crop, _, targeted_by)| {
                let taken = targeted_by.is_some_and(|targeted_by| {
                    targeted_by
                        .iter()
                        .any(|source| is_harvester.contains(source))
                });

                !taken && !claimed.contains(crop)
            })
            .min_by(|(_, a, _), (_, b, _)| {
                let a = a.translation.xz().distance(position);
                let b = b.translation.xz().distance(position);

                a.total_cmp(&b)
            });

        if let Some((crop, _, _)) = nearest {
            claimed.push(crop);
            commands.entity(harvester).insert(Target(crop));
        }
    }
}

fn drop_unripe_targets(
    unripe: On<Remove<Ripe>>,
    crops: Query<&TargetedBy, With<Harvestable>>,
    harvesters: Query<(), With<Harvester>>,
    mut commands: Commands,
) {
    let Ok(targeted_by) = crops.get(unripe.entity) else {
        return;
    };

    for harvester in targeted_by
        .iter()
        .filter(|source| harvesters.contains(*source))
    {
        commands.entity(harvester).try_remove::<Target>();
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
            .is_some_and(|crop| {
                transform.translation.xz().distance(crop.translation.xz())
                    <= harvester.reach + REACH_TOLERANCE
            });

        if reaches && !harvesting {
            commands.entity(entity).insert(Harvesting);
        } else if !reaches && harvesting {
            commands.entity(entity).remove::<Harvesting>();
        }
    }
}

fn harvest(
    mut commands: Commands,
    mut finished: MessageReader<TimerFinished<HarvestWork>>,
    mut harvesters: Query<(&Target, &mut HarvestWork), With<Harvesting>>,
    mut crops: Query<(&mut Growth, &Harvestable)>,
    mut harvested: MessageWriter<Harvested>,
) {
    for work in finished.read() {
        let Ok((target, mut timer)) = harvesters.get_mut(work.entity) else {
            continue;
        };

        let crop = target.0;

        timer.reset();
        commands
            .entity(work.entity)
            .remove::<(Target, Harvesting)>();

        let Ok((mut growth, harvestable)) = crops.get_mut(crop) else {
            continue;
        };

        if !growth.is_ripe() {
            continue;
        }

        growth.reset();
        commands.entity(crop).try_remove::<Ripe>();
        harvested.write(Harvested {
            harvester: work.entity,
            item: harvestable.item.clone(),
            amount: harvestable.amount,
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

    fn crop(app: &mut App, growth_time: Duration, x: f32) -> Entity {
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
                Harvester { reach: 0.6 },
                HarvestWork::new(work),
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
        let crop = crop(&mut app, STEP, 0.0);
        let first = harvester(&mut app, Duration::from_secs(5), 1.0);
        let second = harvester(&mut app, Duration::from_secs(5), -1.0);
        app.world_mut().entity_mut(first).insert(AutoHarvest);
        app.world_mut().entity_mut(second).insert(AutoHarvest);

        app.advance_by(STEP * 3);

        let targets = [target_of(&app, first), target_of(&app, second)];
        assert_eq!(targets.iter().flatten().count(), 1, "{targets:?}");
        assert!(targets.contains(&Some(crop)));
    }

    #[test]
    fn two_harvesters_finishing_on_the_same_tick_collect_once() {
        let mut app = app();
        let crop = crop(&mut app, STEP, 0.0);

        for x in [0.5, -0.5] {
            let harvester = harvester(&mut app, Duration::from_secs(1), x);
            app.world_mut().entity_mut(harvester).insert(Target(crop));
        }

        app.advance_by(Duration::from_millis(1100));

        assert_eq!(collected(&app), 1);
    }

    #[test]
    fn crop_ripening_this_tick_is_harvested_this_tick() {
        let mut app = app();
        let crop = crop(&mut app, STEP, 0.0);
        let harvester = harvester(&mut app, STEP, 0.5);
        app.world_mut().entity_mut(harvester).insert(Target(crop));

        app.update();

        assert_eq!(collected(&app), 1);
    }

    #[test]
    fn harvest_resets_growth_removes_ripe_and_the_target() {
        let mut app = app();
        let crop = crop(&mut app, Duration::from_secs(10), 0.0);
        let harvester = harvester(&mut app, Duration::from_secs(1), 0.5);
        app.world_mut()
            .get_mut::<Growth>(crop)
            .unwrap()
            .advance(Duration::from_secs(10));
        app.world_mut()
            .entity_mut(harvester)
            .insert((Target(crop), AutoHarvest));

        app.advance_by(Duration::from_millis(1100));

        assert_eq!(
            app.world().resource::<Collected>().0[0].harvester,
            harvester
        );
        assert!(app.world().get::<Ripe>(crop).is_none());
        assert!(app.world().get::<Growth>(crop).unwrap().progress() < 0.1);
        assert_eq!(target_of(&app, harvester), None);
    }

    #[test]
    fn harvester_drops_a_crop_that_is_no_longer_ripe_but_keeps_other_targets() {
        let mut app = app();
        let crop = crop(&mut app, STEP, 0.0);
        let enemy = app.world_mut().spawn(Transform::default()).id();
        let late = harvester(&mut app, Duration::from_secs(5), 3.0);
        let fighter = harvester(&mut app, Duration::from_secs(5), 3.0);
        app.world_mut().entity_mut(late).insert(Target(crop));
        app.world_mut().entity_mut(fighter).insert(Target(enemy));
        app.update();

        app.world_mut().get_mut::<Growth>(crop).unwrap().reset();
        app.world_mut().entity_mut(crop).remove::<Ripe>();

        assert_eq!(target_of(&app, late), None);
        assert_eq!(target_of(&app, fighter), Some(enemy));
    }
}
