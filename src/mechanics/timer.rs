//! Component timers: one system ticks every timer of a type and announces when it finishes.
//!
//! A plugin that owns a timer component registers [`TimerPlugin`] for it and reacts to
//! [`TimerFinished`] in [`Phase::React`]. The timer only advances for entities matching the plugin's
//! filter; [`WhenIdle`] says what happens to the others. [`LifetimePlugin`] uses it to despawn
//! entities with a [`Lifetime`].

use std::marker::PhantomData;
use std::ops::DerefMut;
use std::time::Duration;

use bevy::ecs::component::Mutable;
use bevy::ecs::query::QueryFilter;
use bevy::prelude::*;

use crate::mechanics::Phase;

/// What a timer does on a tick where its entity does not match the active filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WhenIdle {
    /// Keeps its elapsed time.
    #[default]
    Pause,
    /// Goes back to zero.
    Reset,
    /// Advances anyway.
    Continue,
}

/// Sent each time the timer `T` of `entity` finishes.
#[derive(Message)]
pub struct TimerFinished<T: Component> {
    /// The entity owning the timer.
    pub entity: Entity,
    marker: PhantomData<fn() -> T>,
}

impl<T: Component> TimerFinished<T> {
    fn new(entity: Entity) -> Self {
        Self {
            entity,
            marker: PhantomData,
        }
    }
}

/// Despawns its entity when the timer finishes.
#[derive(Component, Debug, Clone, Deref, DerefMut)]
pub struct Lifetime(pub Timer);

impl Lifetime {
    /// A lifetime ending after `duration`.
    pub fn new(duration: Duration) -> Self {
        Self(Timer::new(duration, TimerMode::Once))
    }
}

#[derive(Resource)]
struct IdleRule<T> {
    when_idle: WhenIdle,
    marker: PhantomData<fn() -> T>,
}

/// Ticks every `T` timer in [`Phase::Tick`] while its entity matches `F`.
pub struct TimerPlugin<T, F = ()> {
    when_idle: WhenIdle,
    marker: PhantomData<fn() -> (T, F)>,
}

impl<T> Default for TimerPlugin<T> {
    fn default() -> Self {
        Self {
            when_idle: WhenIdle::default(),
            marker: PhantomData,
        }
    }
}

impl<T, F> TimerPlugin<T, F> {
    /// Advances the timer only for entities matching the query filter `G`.
    pub fn active_when<G>(self) -> TimerPlugin<T, G> {
        TimerPlugin {
            when_idle: self.when_idle,
            marker: PhantomData,
        }
    }

    /// Sets what an idle timer does.
    pub fn when_idle(mut self, when_idle: WhenIdle) -> Self {
        self.when_idle = when_idle;
        self
    }
}

impl<T, F> Plugin for TimerPlugin<T, F>
where
    T: Component<Mutability = Mutable> + DerefMut<Target = Timer>,
    F: QueryFilter + 'static,
{
    fn build(&self, app: &mut App) {
        assert!(
            !app.world().contains_resource::<IdleRule<T>>(),
            "TimerPlugin<{}> added twice: each timer type has one owner",
            std::any::type_name::<T>()
        );

        app.add_message::<TimerFinished<T>>()
            .insert_resource(IdleRule::<T> {
                when_idle: self.when_idle,
                marker: PhantomData,
            })
            .add_systems(FixedUpdate, tick_timers::<T, F>.in_set(Phase::Tick));
    }
}

/// Despawns entities whose [`Lifetime`] finished.
pub struct LifetimePlugin;

impl Plugin for LifetimePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(TimerPlugin::<Lifetime>::default().when_idle(WhenIdle::Continue))
            .add_systems(FixedUpdate, expire_lifetimes.in_set(Phase::React));
    }
}

fn tick_timers<T, F>(
    time: Res<Time>,
    rule: Res<IdleRule<T>>,
    mut timers: Query<(Entity, &mut T)>,
    active: Query<(), (With<T>, F)>,
    mut finished: MessageWriter<TimerFinished<T>>,
) where
    T: Component<Mutability = Mutable> + DerefMut<Target = Timer>,
    F: QueryFilter + 'static,
{
    for (entity, mut timer) in &mut timers {
        let advances = active.contains(entity) || rule.when_idle == WhenIdle::Continue;

        if !advances {
            if rule.when_idle == WhenIdle::Reset {
                timer.reset();
            }

            continue;
        }

        timer.tick(time.delta());

        for _ in 0..timer.times_finished_this_tick() {
            finished.write(TimerFinished::new(entity));
        }
    }
}

fn expire_lifetimes(mut finished: MessageReader<TimerFinished<Lifetime>>, mut commands: Commands) {
    for expired in finished.read() {
        commands.entity(expired.entity).try_despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TestApp;

    #[derive(Component, Deref, DerefMut)]
    struct Work(Timer);

    #[derive(Component)]
    struct Active;

    #[derive(Resource, Default)]
    struct Finished(u32);

    fn count_finished(
        mut finished: MessageReader<TimerFinished<Work>>,
        mut count: ResMut<Finished>,
    ) {
        count.0 += finished.read().count() as u32;
    }

    fn app(plugin: TimerPlugin<Work, With<Active>>) -> App {
        let mut app = App::headless();

        app.add_plugins(plugin)
            .init_resource::<Finished>()
            .add_systems(FixedUpdate, count_finished.in_set(Phase::React));

        app
    }

    fn spawn(app: &mut App, mode: TimerMode, active: bool) -> Entity {
        let mut entity = app
            .world_mut()
            .spawn(Work(Timer::new(Duration::from_secs(1), mode)));

        if active {
            entity.insert(Active);
        }

        entity.id()
    }

    fn elapsed(app: &App, entity: Entity) -> Duration {
        app.world().get::<Work>(entity).unwrap().elapsed()
    }

    fn finished(app: &App) -> u32 {
        app.world().resource::<Finished>().0
    }

    fn plugin(when_idle: WhenIdle) -> TimerPlugin<Work, With<Active>> {
        TimerPlugin::<Work>::default()
            .active_when::<With<Active>>()
            .when_idle(when_idle)
    }

    #[test]
    #[should_panic(expected = "added twice")]
    fn a_timer_type_has_one_owner() {
        app(plugin(WhenIdle::Pause)).add_plugins(TimerPlugin::<Work>::default());
    }

    #[test]
    fn only_entities_matching_the_filter_advance() {
        let mut app = app(plugin(WhenIdle::Pause));
        let active = spawn(&mut app, TimerMode::Once, true);
        let idle = spawn(&mut app, TimerMode::Once, false);

        app.advance_by(Duration::from_millis(500));

        assert!(elapsed(&app, active) >= Duration::from_millis(500));
        assert_eq!(elapsed(&app, idle), Duration::ZERO);
    }

    #[test]
    fn idle_timers_pause_reset_or_continue() {
        for (when_idle, expected) in [
            (WhenIdle::Pause, Duration::from_millis(500)),
            (WhenIdle::Reset, Duration::ZERO),
            (WhenIdle::Continue, Duration::from_millis(1000)),
        ] {
            let mut app = app(plugin(when_idle));
            let entity = spawn(&mut app, TimerMode::Once, true);

            app.advance_by(Duration::from_millis(500));
            app.world_mut().entity_mut(entity).remove::<Active>();
            app.advance_by(Duration::from_millis(500));

            assert_eq!(elapsed(&app, entity), expected, "{when_idle:?}");
        }
    }

    #[test]
    fn once_timers_finish_once_and_repeating_timers_every_interval() {
        let mut app = app(plugin(WhenIdle::Pause));
        spawn(&mut app, TimerMode::Once, true);

        app.advance_by(Duration::from_millis(3500));

        assert_eq!(finished(&app), 1);

        let mut app = self::app(plugin(WhenIdle::Pause));
        spawn(&mut app, TimerMode::Repeating, true);

        app.advance_by(Duration::from_millis(3500));

        assert_eq!(finished(&app), 3);
    }

    #[test]
    fn lifetime_despawns_its_entity_when_it_ends() {
        let mut app = App::headless();
        app.add_plugins(LifetimePlugin);
        let entity = app
            .world_mut()
            .spawn(Lifetime::new(Duration::from_secs(1)))
            .id();

        app.advance_by(Duration::from_millis(900));

        assert!(app.world().get_entity(entity).is_ok());

        app.advance_by(Duration::from_millis(200));

        assert!(app.world().get_entity(entity).is_err());
    }
}
