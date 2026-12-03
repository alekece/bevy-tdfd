//! Menu, level timeline and results.
//!
//! Owns the level's start and end transitions and the timeline panel: a line of text with the time
//! and the level's phase above a bar spanning the whole [`Timeline`], with a cursor at the current
//! time, the final sell window and one marker per wave of the [`WaveScript`], colored by its enemy
//! recipe from [`Recipes`]. Waves due after the timeline's end sit at the end of the bar. The
//! markers are spawned when the level starts, since its waves are fixed until the next level; each
//! frame only moves the cursor and dims the waves that have spawned. It reads map, enemy and
//! crystal state through public resources and components; the other gameplay plugins reset their
//! own resources when a level starts. A level is won once its timeline has elapsed, every wave has
//! spawned and no [`Enemy`] remains while the crystal stands; it is lost as soon as the crystal
//! breaks.

use std::fmt;
use std::time::Duration;

use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button};

use crate::content::{Enemy, Recipes};
use crate::game::{
    Difficulty, GameSet, GameState, LevelClock, LevelOutcome, LevelStatus, SelectedDifficulty,
    Timeline,
};
use crate::hud::CORNER_PANEL_MAX_WIDTH;
use crate::map::Crystal;
use crate::mechanics::health::Health;
use crate::waves::{Wave, WaveScript};

const MENU_BACKGROUND: Color = Color::srgb(0.13, 0.18, 0.2);
const BUTTON_COLOR: Color = Color::srgb(0.28, 0.44, 0.34);
/// Width of the timeline panel, in pixels; [`CORNER_PANEL_MAX_WIDTH`] still caps it.
const TIMELINE_WIDTH: f32 = 560.0;
const TIMELINE_BACKGROUND: Color = Color::srgba(0.0, 0.0, 0.0, 0.45);
/// Height of the timeline bar, in pixels.
const TRACK_HEIGHT: f32 = 14.0;
/// Space above and below the bar for the wave labels, in pixels.
const LABEL_ROOM: f32 = 18.0;
const TRACK_COLOR: Color = Color::srgb(0.22, 0.24, 0.26);
const ELAPSED_COLOR: Color = Color::srgba(1.0, 1.0, 1.0, 0.25);
const SELL_WINDOW_COLOR: Color = Color::srgb(0.86, 0.68, 0.28);
const CURSOR_COLOR: Color = Color::WHITE;
const WAVE_LABEL_COLOR: Color = Color::WHITE;
/// Opacity of the marker of a wave that has spawned.
const PASSED_ALPHA: f32 = 0.35;

/// The result of the most recently played level.
#[derive(Debug, Clone, Copy)]
pub struct LevelResult {
    outcome: LevelOutcome,
    crystal_health_percent: f32,
}

impl LevelResult {
    /// Whether the player completed the level.
    pub fn outcome(&self) -> LevelOutcome {
        self.outcome
    }

    /// The crystal's remaining health as a percentage.
    pub fn crystal_health_percent(&self) -> f32 {
        self.crystal_health_percent
    }
}

#[derive(Resource, Debug, Default)]
struct LevelResults(Option<LevelResult>);

/// Starts the level on the selected difficulty.
#[derive(Event, Debug)]
pub struct StartLevel {
    pub difficulty: Difficulty,
}

#[derive(Component, Debug)]
struct DifficultyButton(Difficulty);

#[derive(Component, Debug)]
struct TimelineText;

/// The line at the current time on the timeline bar.
#[derive(Component, Debug)]
struct TimelineCursor;

/// The part of the timeline bar that has elapsed.
#[derive(Component, Debug)]
struct TimelineFill;

/// A wave's tick or label on the timeline bar.
#[derive(Component, Debug)]
struct WaveMarker {
    wave: Wave,
    /// Color while the wave is still coming.
    color: Color,
}

impl WaveMarker {
    /// The marker's color at level time `elapsed`, dimmed once its wave has spawned.
    fn color_at(&self, elapsed: Duration) -> Color {
        if self.wave.is_due(elapsed) {
            self.color.with_alpha(PASSED_ALPHA)
        } else {
            self.color
        }
    }
}

/// A wave's enemy count and name, for the player.
struct WaveLabel<'a>(&'a Wave);

impl fmt::Display for WaveLabel<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} {}",
            self.0.count,
            self.0.enemy.replace('_', " ")
        )
    }
}

#[derive(Component, Debug)]
struct ResultsText;

/// Owns the menu, timeline display and level outcome transitions.
pub struct LevelFlowPlugin;

impl Plugin for LevelFlowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LevelResults>()
            .add_observer(start_level)
            .add_observer(select_difficulty_button)
            .add_systems(OnEnter(GameState::Menu), spawn_menu)
            .add_systems(
                Update,
                select_difficulty_key.run_if(in_state(GameState::Menu)),
            )
            .add_systems(OnEnter(GameState::InLevel), (reset_result, spawn_timeline))
            .add_systems(
                Update,
                (update_timeline, update_timeline_bar).in_set(GameSet::Presentation),
            )
            .add_systems(FixedUpdate, check_level_end.in_set(GameSet::Outcome))
            .add_systems(OnEnter(GameState::Results), spawn_results)
            .add_systems(Update, return_to_menu.run_if(in_state(GameState::Results)));
        app.add_systems(Update, update_results.run_if(in_state(GameState::Results)));
    }
}

fn spawn_menu(mut commands: Commands) {
    commands.spawn((
        Name::new("Difficulty menu"),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(18),
            ..default()
        },
        BackgroundColor(MENU_BACKGROUND),
        DespawnOnExit(GameState::Menu),
        children![
            (
                Text::new("Top Dungeon Farmer Defense"),
                TextFont::from_font_size(36.0),
                TextColor(Color::WHITE)
            ),
            (
                Text::new("Choose your difficulty"),
                TextFont::from_font_size(22.0),
                TextColor(Color::WHITE)
            ),
            (
                Button,
                DifficultyButton(Difficulty::Easy),
                Node {
                    width: px(220),
                    height: px(48),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(BUTTON_COLOR),
                children![(
                    Text::new("Easy"),
                    TextFont::from_font_size(20.0),
                    TextColor(Color::WHITE)
                )]
            ),
            (
                Button,
                DifficultyButton(Difficulty::Normal),
                Node {
                    width: px(220),
                    height: px(48),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(BUTTON_COLOR),
                children![(
                    Text::new("Normal"),
                    TextFont::from_font_size(20.0),
                    TextColor(Color::WHITE)
                )]
            ),
            (
                Button,
                DifficultyButton(Difficulty::Hard),
                Node {
                    width: px(220),
                    height: px(48),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(BUTTON_COLOR),
                children![(
                    Text::new("Hard"),
                    TextFont::from_font_size(20.0),
                    TextColor(Color::WHITE)
                )]
            ),
            (
                Text::new("Or press 1, 2 or 3"),
                TextFont::from_font_size(16.0),
                TextColor(Color::WHITE)
            ),
        ],
    ));
}

fn select_difficulty_button(
    event: On<Activate>,
    buttons: Query<&DifficultyButton>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(event.entity) else {
        return;
    };

    commands.trigger(StartLevel {
        difficulty: button.0,
    });
}

fn select_difficulty_key(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>) {
    let difficulty = if keys.just_pressed(KeyCode::Digit1) {
        Some(Difficulty::Easy)
    } else if keys.just_pressed(KeyCode::Digit2) {
        Some(Difficulty::Normal)
    } else if keys.just_pressed(KeyCode::Digit3) {
        Some(Difficulty::Hard)
    } else {
        None
    };

    if let Some(difficulty) = difficulty {
        commands.trigger(StartLevel { difficulty });
    }
}

fn start_level(
    event: On<StartLevel>,
    state: Res<State<GameState>>,
    mut selected: ResMut<SelectedDifficulty>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if *state.get() != GameState::Menu {
        return;
    }

    selected.0 = event.difficulty;
    next_state.set(GameState::InLevel);
}

fn reset_result(mut result: ResMut<LevelResults>) {
    result.0 = None;
}

fn spawn_timeline(
    mut commands: Commands,
    timeline: Res<Timeline>,
    waves: Res<WaveScript>,
    recipes: Res<Recipes>,
) {
    let sell_window_start = timeline.fraction(timeline.sell_window_start());

    commands
        .spawn((
            Name::new("Level timeline"),
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                right: px(10),
                top: px(10),
                width: px(TIMELINE_WIDTH),
                max_width: CORNER_PANEL_MAX_WIDTH,
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(6)),
                ..default()
            },
            BackgroundColor(TIMELINE_BACKGROUND),
            DespawnOnExit(GameState::InLevel),
        ))
        .with_children(|panel| {
            panel.spawn((
                TimelineText,
                Pickable::IGNORE,
                Text::default(),
                TextFont::from_font_size(18.0),
            ));
            panel
                .spawn((
                    Name::new("Timeline bar"),
                    Pickable::IGNORE,
                    Node {
                        width: percent(100),
                        height: px(TRACK_HEIGHT),
                        margin: UiRect::vertical(px(LABEL_ROOM)),
                        ..default()
                    },
                    BackgroundColor(TRACK_COLOR),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        Pickable::IGNORE,
                        Node {
                            position_type: PositionType::Absolute,
                            left: percent(sell_window_start * 100.0),
                            width: percent((1.0 - sell_window_start) * 100.0),
                            height: percent(100),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(SELL_WINDOW_COLOR),
                        children![(
                            Pickable::IGNORE,
                            Text::new("sell"),
                            TextFont::from_font_size(11.0),
                            TextColor(Color::BLACK),
                            TextLayout::no_wrap(),
                        )],
                    ));
                    bar.spawn((
                        TimelineFill,
                        Pickable::IGNORE,
                        Node {
                            position_type: PositionType::Absolute,
                            width: percent(0),
                            height: percent(100),
                            ..default()
                        },
                        BackgroundColor(ELAPSED_COLOR),
                    ));

                    for (index, wave) in waves.waves().iter().enumerate() {
                        let fraction = timeline.fraction(wave.at);
                        let color = recipes
                            .enemies
                            .get(&wave.enemy)
                            .map_or(Color::WHITE, |recipe| recipe.visual.color.into());
                        // Alternating rows keeps the labels of close waves apart.
                        let label_top = if index % 2 == 0 {
                            px(-LABEL_ROOM)
                        } else {
                            px(TRACK_HEIGHT + 2.0)
                        };
                        // Labels in the second half grow leftward so they stay on the panel.
                        let (label_left, label_right) = if fraction > 0.5 {
                            (Val::Auto, px(3))
                        } else {
                            (px(3), Val::Auto)
                        };

                        bar.spawn((
                            Name::new("Wave marker"),
                            Pickable::IGNORE,
                            Node {
                                position_type: PositionType::Absolute,
                                left: percent(fraction * 100.0),
                                height: percent(100),
                                ..default()
                            },
                            children![
                                (
                                    WaveMarker {
                                        wave: wave.clone(),
                                        color,
                                    },
                                    Pickable::IGNORE,
                                    Node {
                                        position_type: PositionType::Absolute,
                                        left: px(-1.5),
                                        top: px(-4),
                                        width: px(3),
                                        height: px(TRACK_HEIGHT + 8.0),
                                        ..default()
                                    },
                                    BackgroundColor(color),
                                ),
                                (
                                    WaveMarker {
                                        wave: wave.clone(),
                                        color: WAVE_LABEL_COLOR,
                                    },
                                    Pickable::IGNORE,
                                    Text::new(WaveLabel(wave).to_string()),
                                    TextFont::from_font_size(12.0),
                                    TextColor(WAVE_LABEL_COLOR),
                                    TextLayout::no_wrap(),
                                    Node {
                                        position_type: PositionType::Absolute,
                                        top: label_top,
                                        left: label_left,
                                        right: label_right,
                                        ..default()
                                    },
                                ),
                            ],
                        ));
                    }

                    bar.spawn((
                        TimelineCursor,
                        Pickable::IGNORE,
                        Node {
                            position_type: PositionType::Absolute,
                            left: percent(0),
                            top: px(-6),
                            width: px(3),
                            height: px(TRACK_HEIGHT + 12.0),
                            margin: UiRect::left(px(-1.5)),
                            ..default()
                        },
                        BackgroundColor(CURSOR_COLOR),
                    ));
                });
        });
}

fn update_timeline(
    clock: Res<LevelClock>,
    timeline: Res<Timeline>,
    waves: Res<WaveScript>,
    mut text: Single<&mut Text, With<TimelineText>>,
) {
    let elapsed = clock.elapsed();
    let time_label =
        |time: Duration| format!("{:02}:{:02}", time.as_secs() / 60, time.as_secs() % 60);
    let next_wave = waves
        .waves()
        .iter()
        .find(|wave| !wave.is_due(elapsed))
        .map(|wave| format!("{} at {}", WaveLabel(wave), time_label(wave.at)));
    let phase = if timeline.is_complete(elapsed) && waves.is_finished(elapsed) {
        "Defeat the remaining enemies".to_owned()
    } else if elapsed >= timeline.sell_window_start() {
        match next_wave {
            Some(next_wave) => format!("Final sell window, next wave: {next_wave}"),
            None => "Final sell window".to_owned(),
        }
    } else {
        format!("Next wave: {}", next_wave.as_deref().unwrap_or("none"))
    };

    text.0 = format!(
        "Time {} / {}   {phase}",
        time_label(elapsed),
        time_label(timeline.length),
    );
}

fn update_timeline_bar(
    clock: Res<LevelClock>,
    timeline: Res<Timeline>,
    mut cursor: Single<&mut Node, With<TimelineCursor>>,
    mut fill: Single<&mut Node, (With<TimelineFill>, Without<TimelineCursor>)>,
    // Every UI node has a background, so the labels' text must be excluded.
    mut ticks: Query<(&WaveMarker, &mut BackgroundColor), Without<Text>>,
    mut labels: Query<(&WaveMarker, &mut TextColor)>,
) {
    let elapsed = clock.elapsed();
    let position = percent(timeline.fraction(elapsed) * 100.0);

    cursor.left = position;
    fill.width = position;

    for (marker, mut color) in &mut ticks {
        color.set_if_neq(BackgroundColor(marker.color_at(elapsed)));
    }

    for (marker, mut color) in &mut labels {
        color.set_if_neq(TextColor(marker.color_at(elapsed)));
    }
}

fn check_level_end(
    clock: Res<LevelClock>,
    timeline: Res<Timeline>,
    waves: Res<WaveScript>,
    enemies: Query<(), With<Enemy>>,
    crystals: Query<&Health, With<Crystal>>,
    mut status: ResMut<LevelStatus>,
    mut result: ResMut<LevelResults>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let mut crystal_health = crystals.iter();

    let level_result = match crystal_health.next() {
        None => LevelResult {
            outcome: LevelOutcome::Defeat,
            crystal_health_percent: 0.0,
        },
        Some(_) if crystal_health.next().is_some() => {
            error!("A level must have exactly one warp crystal");

            return;
        }
        Some(_)
            if !timeline.is_complete(clock.elapsed())
                || !waves.is_finished(clock.elapsed())
                || !enemies.is_empty() =>
        {
            return;
        }
        Some(crystal) => LevelResult {
            outcome: LevelOutcome::Victory,
            crystal_health_percent: crystal.current() / crystal.max() * 100.0,
        },
    };

    *status = LevelStatus::Ended(level_result.outcome);
    result.0 = Some(level_result);
    next_state.set(GameState::Results);
}

fn spawn_results(mut commands: Commands, result: Res<LevelResults>) {
    let Some(result) = result.0 else {
        error!("The results screen requires a completed level");

        return;
    };
    let outcome = match result.outcome() {
        LevelOutcome::Victory => "Level complete!",
        LevelOutcome::Defeat => "The warp crystal was destroyed",
    };

    commands.spawn((
        Name::new("Level results"),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(18),
            ..default()
        },
        BackgroundColor(MENU_BACKGROUND),
        DespawnOnExit(GameState::Results),
        children![
            (
                Text::new(outcome),
                TextFont::from_font_size(32.0),
                TextColor(Color::WHITE)
            ),
            (
                ResultsText,
                Text::default(),
                TextFont::from_font_size(22.0),
                TextColor(Color::WHITE)
            ),
            (
                Text::new("Press R to return to the menu"),
                TextFont::from_font_size(16.0),
                TextColor(Color::WHITE)
            ),
        ],
    ));
}

fn update_results(result: Res<LevelResults>, mut text: Single<&mut Text, With<ResultsText>>) {
    if let Some(result) = result.0 {
        text.0 = format!(
            "Warp Crystal: {:.0}% remaining",
            result.crystal_health_percent()
        );
    }
}

fn return_to_menu(keys: Res<ButtonInput<KeyCode>>, mut next_state: ResMut<NextState<GameState>>) {
    if keys.just_pressed(KeyCode::KeyR) {
        next_state.set(GameState::Menu);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::content::{ContentPlugin, Enemy};
    use crate::farmer::testing::{Farm, SEED};
    use crate::farmer::{Farmer, FarmerPlugin, SeedConfig};
    use crate::game::{Difficulty, DifficultySettings, GameState, SelectedDifficulty, Timeline};
    use crate::map::Crystal;
    use crate::map::testing::layout;
    use crate::mechanics::harvest::HarvestPlugin;
    use crate::mechanics::health::{Damage, Health, HealthPlugin};
    use crate::mechanics::inventory::Inventory;
    use crate::mechanics::trade::Gold;
    use crate::stage::CursorGround;
    use crate::testing::{STEP, TestApp};
    use crate::waves::Wave;

    fn timeline() -> Timeline {
        Timeline {
            length: Duration::from_secs(5),
            sell_window: Duration::from_secs(2),
        }
    }

    fn waves() -> WaveScript {
        WaveScript::from(vec![Wave {
            at: Duration::from_secs(1),
            enemy: "a".to_owned(),
            count: 1,
        }])
    }

    fn flow_app() -> App {
        flow_app_with(waves())
    }

    fn flow_app_with(waves: WaveScript) -> App {
        let mut app = App::level();

        app.add_plugins((HealthPlugin, LevelFlowPlugin))
            .init_resource::<Recipes>()
            .insert_resource(timeline())
            .insert_resource(waves);
        app.world_mut().spawn((
            Crystal,
            Health::new(100.0),
            Transform::from_xyz(0.0, 0.0, 0.0),
        ));
        app.enter(GameState::InLevel);

        app
    }

    fn difficulty_app() -> App {
        let mut app = App::level();
        let difficulties = ron::from_str::<DifficultySettings>(
            "(easy: (seeds: 5, gold: 30), normal: (seeds: 3, gold: 15), hard: (seeds: 1, gold: 5))",
        )
        .unwrap();

        app.add_plugins((LevelFlowPlugin, HarvestPlugin, FarmerPlugin, ContentPlugin))
            .init_resource::<CursorGround>()
            .insert_resource(Farm::new(0).farmer)
            .insert_resource(SeedConfig {
                item: SEED.to_owned(),
                crop: "a".to_owned(),
            })
            .insert_resource(difficulties)
            .insert_resource(timeline())
            .insert_resource(waves())
            .insert_resource(layout())
            .enter(GameState::Menu);

        app
    }

    /// Each wave label's text, text alpha and background alpha.
    fn wave_labels(app: &mut App) -> Vec<(String, f32, f32)> {
        let mut labels: Vec<_> = app
            .world_mut()
            .query_filtered::<(&Text, &TextColor, &BackgroundColor), With<WaveMarker>>()
            .iter(app.world())
            .map(|(text, color, background)| {
                (text.0.clone(), color.0.alpha(), background.0.alpha())
            })
            .collect();
        labels.sort_by(|first, second| first.0.cmp(&second.0));

        labels
    }

    fn wave_tick_alphas(app: &mut App) -> Vec<f32> {
        let mut alphas: Vec<_> = app
            .world_mut()
            .query_filtered::<&BackgroundColor, (With<WaveMarker>, Without<Text>)>()
            .iter(app.world())
            .map(|color| color.0.alpha())
            .collect();
        alphas.sort_by(f32::total_cmp);

        alphas
    }

    #[test]
    fn timeline_bar_marks_each_wave_and_dims_the_spawned_ones() {
        let mut app = flow_app_with(WaveScript::from(vec![
            Wave {
                at: Duration::from_secs(1),
                enemy: "green_ant".to_owned(),
                count: 2,
            },
            Wave {
                at: Duration::from_secs(3),
                enemy: "a".to_owned(),
                count: 1,
            },
        ]));
        app.update();

        assert_eq!(
            wave_labels(&mut app),
            [
                ("1 a".to_owned(), 1.0, 0.0),
                ("2 green ant".to_owned(), 1.0, 0.0)
            ]
        );
        assert_eq!(wave_tick_alphas(&mut app), [1.0, 1.0]);

        app.advance_by(Duration::from_secs(1));

        assert_eq!(
            wave_labels(&mut app),
            [
                ("1 a".to_owned(), 1.0, 0.0),
                ("2 green ant".to_owned(), PASSED_ALPHA, 0.0)
            ]
        );
        assert_eq!(wave_tick_alphas(&mut app), [PASSED_ALPHA, 1.0]);
    }

    #[test]
    fn timeline_bar_has_no_markers_without_waves() {
        let mut app = flow_app_with(WaveScript::default());
        app.update();

        assert!(wave_labels(&mut app).is_empty());
    }

    #[test]
    fn selected_difficulty_applies_starting_seeds_and_gold() {
        let mut app = difficulty_app();

        app.world_mut().trigger(StartLevel {
            difficulty: Difficulty::Hard,
        });
        app.update();

        assert_eq!(
            app.world().resource::<SelectedDifficulty>().0,
            Difficulty::Hard
        );
        let (inventory, gold) = app
            .world_mut()
            .query_filtered::<(&Inventory, &Gold), With<Farmer>>()
            .single(app.world())
            .unwrap();
        assert_eq!(inventory.count(SEED), 1);
        assert_eq!(gold.amount(), 5);
    }

    #[test]
    fn level_wins_only_after_timeline_and_final_sell_window() {
        let mut app = flow_app();

        app.advance_by(Duration::from_secs(4));
        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::InLevel
        );

        let crystal = app
            .world_mut()
            .query_filtered::<Entity, With<Crystal>>()
            .single(app.world())
            .unwrap();
        app.world_mut().write_message(Damage {
            target: crystal,
            amount: 45.0,
        });
        app.advance_by(Duration::from_secs(1));

        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Results
        );
        assert_eq!(
            app.world().resource::<LevelResults>().0.unwrap().outcome(),
            LevelOutcome::Victory
        );
        assert_eq!(
            app.world()
                .resource::<LevelResults>()
                .0
                .unwrap()
                .crystal_health_percent(),
            55.0
        );
    }

    fn state(app: &App) -> GameState {
        *app.world().resource::<State<GameState>>().get()
    }

    #[test]
    fn living_enemy_keeps_the_level_going_after_the_timeline() {
        let mut app = flow_app();
        let enemy = app.world_mut().spawn((Enemy, Health::new(1.0))).id();

        app.advance_by(Duration::from_secs(6));
        assert_eq!(state(&app), GameState::InLevel);

        app.world_mut().write_message(Damage {
            target: enemy,
            amount: 1.0,
        });
        // The enemy dies in Resolve and the outcome is checked later in the same tick.
        app.update();

        assert_eq!(
            *app.world().resource::<LevelStatus>(),
            LevelStatus::Ended(LevelOutcome::Victory)
        );
    }

    #[test]
    fn level_waits_for_a_wave_scheduled_after_the_timeline() {
        let mut app = flow_app();
        app.insert_resource(WaveScript::from(vec![Wave {
            at: Duration::from_secs(7),
            enemy: "a".to_owned(),
            count: 1,
        }]));

        app.advance_by(Duration::from_secs(6));
        assert_eq!(state(&app), GameState::InLevel);

        app.advance_by(Duration::from_secs(1));
        assert_eq!(state(&app), GameState::Results);
    }

    #[test]
    fn level_stops_on_the_tick_it_ends() {
        let mut app = flow_app();
        app.world_mut()
            .insert_resource(TimeUpdateStrategy::ManualDuration(STEP * 4));
        let crystal = app
            .world_mut()
            .query_filtered::<Entity, With<Crystal>>()
            .single(app.world())
            .unwrap();
        app.world_mut().despawn(crystal);
        let before = app.world().resource::<LevelClock>().elapsed();

        // One frame runs four fixed ticks; only the first one, which ends the level, simulates.
        app.update();

        assert_eq!(
            app.world().resource::<LevelClock>().elapsed(),
            before + STEP
        );
        assert_eq!(
            *app.world().resource::<LevelStatus>(),
            LevelStatus::Ended(LevelOutcome::Defeat)
        );
    }

    #[test]
    fn crystal_destruction_causes_loss_before_timeline_end() {
        let mut app = flow_app();
        app.world_mut().spawn(Enemy);
        let crystal = app
            .world_mut()
            .query_filtered::<Entity, With<Crystal>>()
            .single(app.world())
            .unwrap();
        app.world_mut().despawn(crystal);

        app.advance_by(Duration::from_secs(1));

        assert_eq!(
            *app.world().resource::<State<GameState>>().get(),
            GameState::Results
        );
        assert_eq!(
            app.world().resource::<LevelResults>().0.unwrap().outcome(),
            LevelOutcome::Defeat
        );
        assert_eq!(
            app.world()
                .resource::<LevelResults>()
                .0
                .unwrap()
                .crystal_health_percent(),
            0.0
        );
    }
}
