//! Game flow shared by every gameplay plugin.
//!
//! Owns the app states, the game's own schedule sets, the level clock and the difficulty choice.
//! Simulation systems run in the mechanics' [`Phase`] sets; this plugin adds [`GameSet::Clock`]
//! before them and [`GameSet::Outcome`] after them, and gates all of them so they only run while a
//! level is played and [`LevelStatus::Running`]. Input and presentation run in `Update`, gated the
//! same way.

use std::time::Duration;

use bevy::prelude::*;
use serde::Deserialize;

use crate::mechanics::Phase;

/// Top-level flow of the game.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GameState {
    /// Waiting for the level definition to load.
    #[default]
    Loading,
    /// Choosing a difficulty.
    Menu,
    /// Playing a level.
    InLevel,
    /// Showing the outcome of the last level.
    Results,
}

/// How generous the starting resources are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

/// The difficulty the next level starts with.
#[derive(Resource, Debug, Default)]
pub struct SelectedDifficulty(pub Difficulty);

/// Seeds and gold a level starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartingResources {
    pub seeds: u32,
    pub gold: u32,
}

/// Starting resources for each difficulty.
#[derive(Resource, Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DifficultySettings {
    easy: StartingResources,
    normal: StartingResources,
    hard: StartingResources,
}

impl DifficultySettings {
    /// Returns the starting resources of `difficulty`.
    pub fn starting_resources(&self, difficulty: Difficulty) -> StartingResources {
        match difficulty {
            Difficulty::Easy => self.easy,
            Difficulty::Normal => self.normal,
            Difficulty::Hard => self.hard,
        }
    }

    /// The same starting resources for every difficulty.
    #[cfg(test)]
    pub fn uniform(resources: StartingResources) -> Self {
        Self {
            easy: resources,
            normal: resources,
            hard: resources,
        }
    }
}

/// The level timeline: waves happen before the final sell window. The level cannot be won before
/// the whole timeline has elapsed, and lasts longer while enemies remain.
#[derive(Resource, Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timeline {
    /// Shortest level length, sell window included.
    #[serde(with = "humantime_serde")]
    pub length: Duration,
    /// Quiet time at the end of the level to sell or eat the remaining crops.
    #[serde(with = "humantime_serde")]
    pub sell_window: Duration,
}

impl Timeline {
    /// When the final sell window opens.
    pub fn sell_window_start(&self) -> Duration {
        self.length.saturating_sub(self.sell_window)
    }

    /// Whether the level has run its whole timeline, final sell window included, at `elapsed`.
    pub fn is_complete(&self, elapsed: Duration) -> bool {
        elapsed >= self.length
    }

    /// Where `time` falls along the timeline, from 0 at its start to 1 at its end. Times at or past
    /// the end, which is every time on a zero-length timeline, fall at 1.
    pub fn fraction(&self, time: Duration) -> f32 {
        if time >= self.length {
            return 1.0;
        }

        time.as_secs_f32() / self.length.as_secs_f32()
    }
}

/// Simulated time since the current level started.
#[derive(Resource, Debug, Default)]
pub struct LevelClock {
    elapsed: Duration,
}

impl LevelClock {
    /// Time elapsed since the level started.
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }
}

/// Whether the level was won or lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelOutcome {
    Victory,
    Defeat,
}

/// Whether the level being played still runs. Set to [`LevelStatus::Ended`] on the tick the level
/// ends, so the remaining fixed ticks of that frame simulate nothing before the state changes.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LevelStatus {
    #[default]
    Running,
    Ended(LevelOutcome),
}

/// The game's own schedule sets. All of them only run while a level is played and
/// [`LevelStatus::Running`].
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameSet {
    /// `Update`: turn player input into orders.
    Input,
    /// `Update`: handle the cargo chooser after field input and before presentation.
    CargoInput,
    /// `FixedUpdate`, before every [`Phase`]: advance the level clock.
    Clock,
    /// `FixedUpdate`, after every [`Phase`]: check for level completion after damage and deaths.
    Outcome,
    /// `Update`: update visuals and UI from the simulation.
    Presentation,
}

/// Owns the game states, the game schedule sets and the level clock; gates the simulation phases.
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<GameState>()
            .init_resource::<SelectedDifficulty>()
            .init_resource::<LevelClock>()
            .init_resource::<LevelStatus>()
            .configure_sets(
                Update,
                (GameSet::Input, GameSet::CargoInput, GameSet::Presentation)
                    .chain()
                    .run_if(in_state(GameState::InLevel))
                    .run_if(level_running),
            )
            .configure_sets(
                FixedUpdate,
                (
                    GameSet::Clock,
                    Phase::Spawn,
                    Phase::Choose,
                    Phase::Steer,
                    Phase::Override,
                    Phase::Move,
                    Phase::Constrain,
                    Phase::Progress,
                    Phase::Sense,
                    Phase::Tick,
                    Phase::React,
                    Phase::Resolve,
                    GameSet::Outcome,
                )
                    .chain()
                    .run_if(in_state(GameState::InLevel))
                    .run_if(level_running),
            )
            .add_systems(OnEnter(GameState::InLevel), start_level_clock)
            .add_systems(FixedUpdate, advance_level_clock.in_set(GameSet::Clock));
    }
}

fn level_running(status: Res<LevelStatus>) -> bool {
    *status == LevelStatus::Running
}

fn start_level_clock(mut clock: ResMut<LevelClock>, mut status: ResMut<LevelStatus>) {
    clock.elapsed = Duration::ZERO;
    *status = LevelStatus::Running;
}

fn advance_level_clock(time: Res<Time>, mut clock: ResMut<LevelClock>) {
    clock.elapsed += time.delta();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timeline(length: Duration) -> Timeline {
        Timeline {
            length,
            sell_window: Duration::ZERO,
        }
    }

    #[test]
    fn fraction_is_the_share_of_the_timeline_elapsed() {
        let timeline = timeline(Duration::from_secs(240));

        assert_eq!(timeline.fraction(Duration::ZERO), 0.0);
        assert_eq!(timeline.fraction(Duration::from_secs(60)), 0.25);
        assert_eq!(timeline.fraction(Duration::from_secs(180)), 0.75);
    }

    #[test]
    fn fraction_clamps_times_past_the_end() {
        let timeline = timeline(Duration::from_secs(240));

        assert_eq!(timeline.fraction(Duration::from_secs(240)), 1.0);
        assert_eq!(timeline.fraction(Duration::from_secs(300)), 1.0);
    }

    #[test]
    fn zero_length_timeline_puts_every_time_at_the_end() {
        let timeline = timeline(Duration::ZERO);

        assert_eq!(timeline.fraction(Duration::ZERO), 1.0);
        assert_eq!(timeline.fraction(Duration::from_secs(5)), 1.0);
    }
}
