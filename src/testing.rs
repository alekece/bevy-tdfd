//! Headless app setup shared by tests.

use std::time::Duration;

use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;

use crate::game::{GamePlugin, GameState};
use crate::mechanics::{MechanicsPlugins, PhasePlugin};

/// One fixed timestep at Bevy's default 64 Hz.
pub const STEP: Duration = Duration::from_micros(15_625);

/// Headless test helpers for [`App`].
pub trait TestApp {
    /// An app with the simulation phases but no game flow, window or renderer. Every update advances
    /// time by exactly one fixed timestep.
    fn headless() -> Self;

    /// A headless app with the shared mechanics plugins, the game flow, asset storage and input
    /// resources.
    fn level() -> Self;

    /// Switches to `state` and runs the transition.
    fn enter(&mut self, state: GameState) -> &mut Self;

    /// Presses a single key for one update, then resets the test keyboard.
    fn tap_key(&mut self, key: KeyCode) -> &mut Self;

    /// Runs updates until `duration` of simulated time has passed.
    fn advance_by(&mut self, duration: Duration) -> &mut Self;
}

impl TestApp for App {
    fn headless() -> Self {
        let mut app = App::new();

        app.add_plugins((MinimalPlugins, PhasePlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(STEP))
            .insert_resource(Time::<Fixed>::from_duration(STEP));
        app.update();

        app
    }

    fn level() -> Self {
        let mut app = App::new();

        app.add_plugins((
            MinimalPlugins,
            StatesPlugin,
            AssetPlugin::default(),
            MechanicsPlugins,
            GamePlugin,
        ))
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(STEP))
        .insert_resource(Time::<Fixed>::from_duration(STEP));
        app.update();

        app
    }

    fn enter(&mut self, state: GameState) -> &mut Self {
        self.world_mut()
            .resource_mut::<NextState<GameState>>()
            .set(state);
        self.update();

        self
    }

    fn tap_key(&mut self, key: KeyCode) -> &mut Self {
        self.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        self.update();
        self.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();

        self
    }

    fn advance_by(&mut self, duration: Duration) -> &mut Self {
        let steps = duration.as_micros().div_ceil(STEP.as_micros());

        for _ in 0..steps {
            self.update();
        }

        self
    }
}
