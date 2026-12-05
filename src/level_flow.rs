//! Menu, level timeline and results.
//!
//! Owns the level's start and end transitions and the timeline panel: a line of text with the time
//! and the level's phase above a bar spanning the whole [`Timeline`], with a cursor at the current
//! time, the final sell window and one marker per wave of the [`WaveScript`], colored by its enemy
//! recipe from [`Recipes`]. The bar extends through overtime waves without moving the authored
//! timeline's final sell window. The markers are spawned when the level starts, since its waves are
//! fixed until the next level; each frame moves the cursor, dims spawned waves and refreshes colors
//! after recipe reloads. It reads map, enemy and crystal state through public resources and
//! components; the other gameplay plugins reset their own resources when a level starts. A level is
//! won once its timeline has elapsed, every wave has spawned and no [`Enemy`] remains while the
//! crystal stands; it is lost as soon as the crystal breaks.

use std::fmt;
use std::time::Duration;

use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, Button};

use crate::content::{Enemy, Recipes};
use crate::game::{
    Difficulty, GameSet, GameState, LevelClock, LevelOutcome, LevelPaused, LevelStatus,
    SelectedDifficulty, Timeline,
};
use crate::hud::CORNER_PANEL_MAX_WIDTH;
use crate::map::Crystal;
use crate::mechanics::health::Health;
use crate::peddler::ShipmentSelection;
use crate::recruiting::Placement;
use crate::waves::{Wave, WaveScript};

const MENU_BACKGROUND: Color = Color::srgb(0.13, 0.18, 0.2);
const BUTTON_COLOR: Color = Color::srgb(0.28, 0.44, 0.34);
/// Width of the timeline panel, in pixels; [`CORNER_PANEL_MAX_WIDTH`] still caps it.
const TIMELINE_WIDTH: f32 = 560.0;
const TIMELINE_BACKGROUND: Color = Color::srgba(0.0, 0.0, 0.0, 0.45);
/// Height of the timeline bar, in pixels.
const TRACK_HEIGHT: f32 = 14.0;
/// Space above and below the bar for the wave labels, in pixels.
const LABEL_ROOM: f32 = 40.0;
const LABEL_LANES: usize = 4;
const LABEL_LANE_GAP: f32 = 18.0;
const LABEL_FONT_SIZE: f32 = 12.0;
const LABEL_CHARACTER_WIDTH: f32 = LABEL_FONT_SIZE * 0.6;
/// Conservative bar width for layouts below the panel's full desktop width.
const LABEL_LAYOUT_WIDTH: f32 = TIMELINE_WIDTH / 2.0;
const TRACK_COLOR: Color = Color::srgb(0.22, 0.24, 0.26);
const ELAPSED_COLOR: Color = Color::srgba(1.0, 1.0, 1.0, 0.25);
const SELL_WINDOW_COLOR: Color = Color::srgb(0.86, 0.68, 0.28);
const CURSOR_COLOR: Color = Color::WHITE;
const WAVE_LABEL_COLOR: Color = Color::WHITE;
/// Opacity of the marker of a wave that has spawned.
const PASSED_ALPHA: f32 = 0.35;

/// A level's rating, from the crystal's remaining health. Only a victory earns one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LevelRating {
    Low,
    Partial,
    Full,
}

impl LevelRating {
    fn from_crystal_health_percent(percent: f32) -> Self {
        if percent >= 100.0 {
            Self::Full
        } else if percent >= 50.0 {
            Self::Partial
        } else {
            Self::Low
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Full => "Full success",
            Self::Partial => "Partial success",
            Self::Low => "Low success",
        }
    }
}

/// The result of the most recently played level.
#[derive(Debug, Clone, Copy)]
pub struct LevelResult {
    outcome: LevelOutcome,
    crystal_health_percent: f32,
    rating: Option<LevelRating>,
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

    /// The level's rating, present only on a victory.
    pub fn rating(&self) -> Option<LevelRating> {
        self.rating
    }
}

#[derive(Resource, Debug, Default)]
struct LevelResults(Option<LevelResult>);

/// The best rating reached for each difficulty during the current session.
#[derive(Resource, Debug, Default)]
struct BestRatings {
    easy: Option<LevelRating>,
    normal: Option<LevelRating>,
    hard: Option<LevelRating>,
}

impl BestRatings {
    fn get(&self, difficulty: Difficulty) -> Option<LevelRating> {
        match difficulty {
            Difficulty::Easy => self.easy,
            Difficulty::Normal => self.normal,
            Difficulty::Hard => self.hard,
        }
    }

    fn record(&mut self, difficulty: Difficulty, rating: LevelRating) {
        let best = match difficulty {
            Difficulty::Easy => &mut self.easy,
            Difficulty::Normal => &mut self.normal,
            Difficulty::Hard => &mut self.hard,
        };

        *best = Some(best.map_or(rating, |current| current.max(rating)));
    }
}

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

/// Authored timeline and overtime duration represented by the bar.
#[derive(Component, Debug, Clone, Copy)]
struct TimelineRange(Duration);

impl TimelineRange {
    fn new(timeline: &Timeline, waves: &WaveScript) -> Self {
        Self(
            waves
                .waves()
                .last()
                .map_or(timeline.length, |wave| timeline.length.max(wave.at)),
        )
    }

    fn fraction(&self, time: Duration) -> f32 {
        if time >= self.0 {
            1.0
        } else {
            time.as_secs_f32() / self.0.as_secs_f32()
        }
    }
}

/// A wave's tick or label on the timeline bar.
#[derive(Component, Debug)]
struct WaveMarker {
    wave: Wave,
    kind: WaveMarkerKind,
}

impl WaveMarker {
    /// The marker's color at level time `elapsed`, dimmed once its wave has spawned.
    fn color_at(&self, recipes: Option<&Recipes>, elapsed: Duration) -> Color {
        let color = match self.kind {
            WaveMarkerKind::Tick => recipes
                .and_then(|recipes| recipes.enemies.get(&self.wave.enemy))
                .map_or(Color::WHITE, |recipe| recipe.visual.color.into()),
            WaveMarkerKind::Label => WAVE_LABEL_COLOR,
        };

        if self.wave.is_due(elapsed) {
            color.with_alpha(PASSED_ALPHA)
        } else {
            color
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum WaveMarkerKind {
    Tick,
    Label,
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

struct WaveLabelPlacement {
    text: String,
    lane: Option<usize>,
}

impl WaveLabelPlacement {
    fn for_waves(waves: &WaveScript, range: &TimelineRange) -> Vec<Self> {
        let mut occupied: [Vec<[(f32, f32); 2]>; LABEL_LANES] = std::array::from_fn(|_| Vec::new());
        let mut placements: Vec<_> = waves
            .waves()
            .iter()
            .map(|wave| {
                let anchor = range.fraction(wave.at) * LABEL_LAYOUT_WIDTH;
                let full = WaveLabel(wave).to_string();

                if let Some(lane) = Self::available_lane(&mut occupied, anchor, &full) {
                    return Self {
                        text: full,
                        lane: Some(lane),
                    };
                }

                let compact = format!("{}x", wave.count);
                Self {
                    text: compact,
                    lane: Self::available_lane(&mut occupied, anchor, &format!("{}x", wave.count)),
                }
            })
            .collect();

        if placements.iter().all(|placement| placement.lane.is_some()) {
            return placements;
        }

        placements = waves
            .waves()
            .iter()
            .enumerate()
            .map(|(index, _)| Self {
                text: format!("{} waves", waves.waves().len()),
                lane: (index == 0).then_some(0),
            })
            .collect();

        placements
    }

    fn available_lane(
        occupied: &mut [Vec<[(f32, f32); 2]>; LABEL_LANES],
        anchor: f32,
        text: &str,
    ) -> Option<usize> {
        let width = text.chars().count() as f32 * LABEL_CHARACTER_WIDTH;
        let fraction = anchor / LABEL_LAYOUT_WIDTH;
        let bounds = [LABEL_LAYOUT_WIDTH, TIMELINE_WIDTH].map(|bar_width| {
            let anchor = fraction * bar_width;

            if fraction > 0.5 {
                (anchor - width - 3.0, anchor - 3.0)
            } else {
                (anchor + 3.0, anchor + width + 3.0)
            }
        });

        let lane = occupied.iter().position(|lane| {
            lane.iter().all(|other| {
                bounds
                    .iter()
                    .zip(other)
                    .all(|((start, end), (other_start, other_end))| {
                        end <= other_start || start >= other_end
                    })
            })
        })?;
        occupied[lane].push(bounds);

        Some(lane)
    }

    fn top(&self) -> Val {
        let lane = self.lane.unwrap_or_default();
        if lane.is_multiple_of(2) {
            px(-LABEL_LANE_GAP - LABEL_LANE_GAP * (lane / 2) as f32)
        } else {
            px(TRACK_HEIGHT + 2.0 + LABEL_LANE_GAP * (lane / 2) as f32)
        }
    }

    fn visibility(&self) -> Visibility {
        if self.lane.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        }
    }
}

#[derive(Component, Debug)]
struct ResultsText;

#[derive(Component, Debug)]
struct PauseMenu;

/// An action offered by the pause menu or the results screen.
#[derive(Component, Debug, Clone, Copy)]
enum MenuAction {
    Resume,
    Retry,
    Quit,
}

/// Owns the menu, timeline display and level outcome transitions.
pub struct LevelFlowPlugin;

impl Plugin for LevelFlowPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LevelResults>()
            .init_resource::<BestRatings>()
            .add_observer(start_level)
            .add_observer(select_difficulty_button)
            .add_observer(menu_action_button)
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
            // `PreUpdate`, after keyboard sampling, so pausing takes effect before this same
            // frame's fixed simulation step, not just the next frame's.
            .add_systems(
                PreUpdate,
                toggle_pause
                    .after(InputSystems)
                    .run_if(in_state(GameState::InLevel)),
            )
            .add_systems(FixedUpdate, check_level_end.in_set(GameSet::Outcome))
            .add_systems(OnEnter(GameState::Restarting), restart_level)
            .add_systems(OnEnter(GameState::Results), spawn_results);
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

/// Forwards straight to a fresh [`GameState::InLevel`], so a retry gets the same `OnExit`/
/// `OnEnter` resets as any other level start, with no UI of its own to show in between.
fn restart_level(mut next_state: ResMut<NextState<GameState>>) {
    next_state.set(GameState::InLevel);
}

fn reset_result(mut result: ResMut<LevelResults>) {
    result.0 = None;
}

/// Opens or closes the pause menu on `Escape`, pausing and resuming the level in step. Yields the
/// key to an open cargo chooser, which already closes itself on `Escape`.
fn toggle_pause(
    keys: Res<ButtonInput<KeyCode>>,
    menu: Query<Entity, With<PauseMenu>>,
    chooser: Query<(), With<ShipmentSelection>>,
    mut paused: ResMut<LevelPaused>,
    mut placement: ResMut<Placement>,
    mut commands: Commands,
) {
    if !keys.just_pressed(KeyCode::Escape) {
        return;
    }

    if paused.0 {
        // Closing always wins over the chooser guard below: the pause menu already covers and
        // blocks it, so this can only happen here if one slipped open alongside it.
        close_pause_menu(&menu, &mut paused, &mut commands);
    } else if chooser.is_empty() {
        // Cancels a defender placement in progress: the pause menu covers the field full-screen, so
        // a click to resume would otherwise land on whatever spot it happens to cover.
        *placement = Placement::Idle;
        spawn_pause_menu(&mut commands);
        paused.0 = true;
    }
}

fn close_pause_menu(
    menu: &Query<Entity, With<PauseMenu>>,
    paused: &mut LevelPaused,
    commands: &mut Commands,
) {
    for menu in menu {
        commands.entity(menu).despawn();
    }

    paused.0 = false;
}

fn spawn_pause_menu(commands: &mut Commands) {
    commands.spawn((
        Name::new("Pause menu"),
        PauseMenu,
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
        DespawnOnExit(GameState::InLevel),
        children![
            (
                Text::new("Paused"),
                TextFont::from_font_size(32.0),
                TextColor(Color::WHITE)
            ),
            menu_button(MenuAction::Resume, "Resume"),
            menu_button(MenuAction::Retry, "Retry"),
            menu_button(MenuAction::Quit, "Quit to menu"),
        ],
    ));
}

/// A button offering `action`, shared by the pause menu and the results screen.
fn menu_button(action: MenuAction, label: &str) -> impl Bundle {
    (
        Button,
        action,
        Node {
            width: px(220),
            height: px(48),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(BUTTON_COLOR),
        children![(
            Text::new(label.to_owned()),
            TextFont::from_font_size(20.0),
            TextColor(Color::WHITE)
        )],
    )
}

/// Handles the pause menu's and the results screen's buttons alike: both close their own panel
/// through its `DespawnOnExit`/explicit despawn and either resume, retry or quit.
fn menu_action_button(
    event: On<Activate>,
    buttons: Query<&MenuAction>,
    menu: Query<Entity, With<PauseMenu>>,
    mut paused: ResMut<LevelPaused>,
    mut next_state: ResMut<NextState<GameState>>,
    mut commands: Commands,
) {
    let Ok(action) = buttons.get(event.entity) else {
        return;
    };

    close_pause_menu(&menu, &mut paused, &mut commands);

    match action {
        MenuAction::Resume => {}
        MenuAction::Retry => next_state.set(GameState::Restarting),
        MenuAction::Quit => next_state.set(GameState::Menu),
    }
}

fn spawn_timeline(
    mut commands: Commands,
    timeline: Res<Timeline>,
    waves: Res<WaveScript>,
    recipes: Res<Recipes>,
) {
    let range = TimelineRange::new(&timeline, &waves);
    let sell_window_start = range.fraction(timeline.sell_window_start());
    let sell_window_end = range.fraction(timeline.length);
    let label_placements = WaveLabelPlacement::for_waves(&waves, &range);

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
                    range,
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
                            width: percent((sell_window_end - sell_window_start) * 100.0),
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

                    for (wave, placement) in waves.waves().iter().zip(label_placements) {
                        let fraction = range.fraction(wave.at);
                        let color = recipes
                            .enemies
                            .get(&wave.enemy)
                            .map_or(Color::WHITE, |recipe| recipe.visual.color.into());
                        let label_top = placement.top();
                        let label_visibility = placement.visibility();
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
                                        kind: WaveMarkerKind::Tick,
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
                                        kind: WaveMarkerKind::Label,
                                    },
                                    Pickable::IGNORE,
                                    Text::new(placement.text),
                                    TextFont::from_font_size(LABEL_FONT_SIZE),
                                    TextColor(WAVE_LABEL_COLOR),
                                    TextLayout::no_wrap(),
                                    label_visibility,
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
    recipes: Option<Res<Recipes>>,
    range: Single<&TimelineRange>,
    mut cursor: Single<&mut Node, With<TimelineCursor>>,
    mut fill: Single<&mut Node, (With<TimelineFill>, Without<TimelineCursor>)>,
    // Every UI node has a background, so the labels' text must be excluded.
    mut ticks: Query<(&WaveMarker, &mut BackgroundColor), Without<Text>>,
    mut labels: Query<(&WaveMarker, &mut TextColor)>,
) {
    let elapsed = clock.elapsed();
    let position = percent(range.fraction(elapsed) * 100.0);

    cursor.left = position;
    fill.width = position;

    for (marker, mut color) in &mut ticks {
        color.set_if_neq(BackgroundColor(
            marker.color_at(recipes.as_deref(), elapsed),
        ));
    }

    for (marker, mut color) in &mut labels {
        color.set_if_neq(TextColor(marker.color_at(recipes.as_deref(), elapsed)));
    }
}

fn check_level_end(
    clock: Res<LevelClock>,
    timeline: Res<Timeline>,
    waves: Res<WaveScript>,
    enemies: Query<(), With<Enemy>>,
    crystals: Query<&Health, With<Crystal>>,
    selected: Res<SelectedDifficulty>,
    mut status: ResMut<LevelStatus>,
    mut result: ResMut<LevelResults>,
    mut best_ratings: ResMut<BestRatings>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    let mut crystal_health = crystals.iter();

    let level_result = match crystal_health.next() {
        None => LevelResult {
            outcome: LevelOutcome::Defeat,
            crystal_health_percent: 0.0,
            rating: None,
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
        Some(crystal) => {
            let crystal_health_percent = crystal.current() / crystal.max() * 100.0;
            let rating = LevelRating::from_crystal_health_percent(crystal_health_percent);

            LevelResult {
                outcome: LevelOutcome::Victory,
                crystal_health_percent,
                rating: Some(rating),
            }
        }
    };

    if let Some(rating) = level_result.rating {
        best_ratings.record(selected.0, rating);
    }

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
            menu_button(MenuAction::Retry, "Retry"),
            menu_button(MenuAction::Quit, "Return to menu"),
        ],
    ));
}

fn update_results(
    result: Res<LevelResults>,
    selected: Res<SelectedDifficulty>,
    best_ratings: Res<BestRatings>,
    mut text: Single<&mut Text, With<ResultsText>>,
) {
    let Some(result) = result.0 else {
        return;
    };
    // Floor rather than round so the displayed percentage never crosses a rating threshold the
    // actual health stayed on the other side of (for example 49.5% must not read as "50%").
    let mut lines = vec![format!(
        "Warp Crystal: {:.0}% remaining",
        result.crystal_health_percent().floor()
    )];

    if let Some(rating) = result.rating() {
        lines.push(format!("Rating: {}", rating.label()));
    }

    if let Some(best) = best_ratings.get(selected.0) {
        lines.push(format!("Best this session: {}", best.label()));
    }

    text.0 = lines.join("\n");
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::content::testing::enemy;
    use crate::content::visual::Rgb;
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
            .init_resource::<Placement>()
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
    fn timeline_range_keeps_overtime_waves_distinct() {
        let timeline = timeline();
        let waves = WaveScript::from(vec![
            Wave {
                at: Duration::from_secs(10),
                enemy: "a".to_owned(),
                count: 1,
            },
            Wave {
                at: Duration::from_secs(15),
                enemy: "a".to_owned(),
                count: 1,
            },
        ]);
        let range = TimelineRange::new(&timeline, &waves);

        assert!(range.fraction(Duration::from_secs(5)) < range.fraction(Duration::from_secs(10)));
        assert!(range.fraction(Duration::from_secs(10)) < range.fraction(Duration::from_secs(15)));
        assert_eq!(range.fraction(timeline.sell_window_start()), 0.2);
        assert_eq!(range.fraction(timeline.length), 1.0 / 3.0);
    }

    #[test]
    fn close_wave_labels_use_distinct_lanes() {
        let timeline = Timeline {
            length: Duration::from_secs(240),
            sell_window: Duration::from_secs(30),
        };
        let waves = WaveScript::from(vec![
            Wave {
                at: Duration::from_secs(118),
                enemy: "green_ant".to_owned(),
                count: 1,
            },
            Wave {
                at: Duration::from_secs(120),
                enemy: "green_ant".to_owned(),
                count: 1,
            },
            Wave {
                at: Duration::from_secs(122),
                enemy: "green_ant".to_owned(),
                count: 1,
            },
        ]);
        let placements =
            WaveLabelPlacement::for_waves(&waves, &TimelineRange::new(&timeline, &waves));
        let lanes: Vec<_> = placements
            .iter()
            .filter_map(|placement| placement.lane)
            .collect();

        assert!(placements.iter().all(|placement| placement.lane.is_some()));
        assert_eq!(lanes.len(), 3);
        assert_ne!(lanes[0], lanes[2]);
    }

    #[test]
    fn timeline_ticks_refresh_when_recipe_colors_change() {
        let mut app = flow_app_with(waves());
        let mut recipe = enemy(&[], 1.0, 1.0);
        recipe.visual.color = Rgb(1.0, 0.0, 0.0);
        app.world_mut()
            .resource_mut::<Recipes>()
            .enemies
            .insert("a".to_owned(), recipe.clone());
        app.update();

        let tick = |app: &mut App| {
            app.world_mut()
                .query_filtered::<&BackgroundColor, (With<WaveMarker>, Without<Text>)>()
                .single(app.world())
                .unwrap()
                .0
        };
        assert_eq!(tick(&mut app), Color::srgb(1.0, 0.0, 0.0));

        recipe.visual.color = Rgb(0.0, 1.0, 0.0);
        app.world_mut()
            .resource_mut::<Recipes>()
            .enemies
            .insert("a".to_owned(), recipe);
        app.update();

        assert_eq!(tick(&mut app), Color::srgb(0.0, 1.0, 0.0));
    }

    #[test]
    fn dense_wave_labels_use_a_readable_summary() {
        let waves = WaveScript::from(
            (0..LABEL_LANES + 1)
                .map(|_| Wave {
                    at: Duration::from_secs(2),
                    enemy: "a".to_owned(),
                    count: 1,
                })
                .collect::<Vec<_>>(),
        );
        let placements =
            WaveLabelPlacement::for_waves(&waves, &TimelineRange::new(&timeline(), &waves));
        let visible: Vec<_> = placements
            .iter()
            .filter(|placement| placement.lane.is_some())
            .collect();

        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].text, "5 waves");
    }

    #[test]
    fn wave_label_layout_accounts_for_narrow_windows() {
        let timeline = Timeline {
            length: Duration::from_secs(240),
            sell_window: Duration::from_secs(30),
        };
        let waves = WaveScript::from(vec![
            Wave {
                at: Duration::from_secs(15),
                enemy: "green_ant".to_owned(),
                count: 1,
            },
            Wave {
                at: Duration::from_secs(45),
                enemy: "green_ant".to_owned(),
                count: 1,
            },
        ]);
        let placements =
            WaveLabelPlacement::for_waves(&waves, &TimelineRange::new(&timeline, &waves));

        assert_ne!(placements[0].lane, placements[1].lane);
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
        assert_eq!(
            app.world().resource::<LevelResults>().0.unwrap().rating(),
            Some(LevelRating::Partial)
        );
    }

    #[test]
    fn best_rating_is_kept_per_difficulty_across_replays() {
        let mut app = flow_app();

        // Round 1 (Normal): 55% remaining is a partial success.
        let crystal = app
            .world_mut()
            .query_filtered::<Entity, With<Crystal>>()
            .single(app.world())
            .unwrap();
        app.world_mut().write_message(Damage {
            target: crystal,
            amount: 45.0,
        });
        app.advance_by(Duration::from_secs(5));
        assert_eq!(
            app.world()
                .resource::<BestRatings>()
                .get(Difficulty::Normal),
            Some(LevelRating::Partial)
        );
        assert!(results_text(&mut app).contains("Best this session: Partial success"));

        // Round 2 (Normal): a full-health replay raises the best.
        app.world_mut().despawn(crystal);
        let crystal = app
            .world_mut()
            .spawn((
                Crystal,
                Health::new(100.0),
                Transform::from_xyz(0.0, 0.0, 0.0),
            ))
            .id();
        app.enter(GameState::InLevel);
        app.advance_by(Duration::from_secs(5));
        assert_eq!(
            app.world().resource::<LevelResults>().0.unwrap().rating(),
            Some(LevelRating::Full)
        );
        assert_eq!(
            app.world()
                .resource::<BestRatings>()
                .get(Difficulty::Normal),
            Some(LevelRating::Full)
        );
        assert!(results_text(&mut app).contains("Best this session: Full success"));

        // Round 3 (Normal): a worse victory does not lower the recorded best.
        app.enter(GameState::InLevel);
        app.world_mut().write_message(Damage {
            target: crystal,
            amount: 40.0,
        });
        app.advance_by(Duration::from_secs(5));
        assert_eq!(
            app.world().resource::<LevelResults>().0.unwrap().rating(),
            Some(LevelRating::Partial)
        );
        assert_eq!(
            app.world()
                .resource::<BestRatings>()
                .get(Difficulty::Normal),
            Some(LevelRating::Full)
        );
        assert!(results_text(&mut app).contains("Best this session: Full success"));

        // Round 4 (Easy): tracked separately from Normal's best, and reaches a lower rating.
        app.world_mut().resource_mut::<SelectedDifficulty>().0 = Difficulty::Easy;
        app.world_mut().despawn(crystal);
        let crystal = app
            .world_mut()
            .spawn((
                Crystal,
                Health::new(100.0),
                Transform::from_xyz(0.0, 0.0, 0.0),
            ))
            .id();
        app.enter(GameState::InLevel);
        app.world_mut().write_message(Damage {
            target: crystal,
            amount: 40.0,
        });
        app.advance_by(Duration::from_secs(5));
        assert_eq!(
            app.world().resource::<BestRatings>().get(Difficulty::Easy),
            Some(LevelRating::Partial)
        );
        assert_eq!(
            app.world()
                .resource::<BestRatings>()
                .get(Difficulty::Normal),
            Some(LevelRating::Full)
        );

        // Round 5 (Easy): a defeat keeps Easy's own best, shown on its own results screen.
        app.world_mut().despawn(crystal);
        app.enter(GameState::InLevel);
        app.advance_by(Duration::from_secs(1));
        assert_eq!(
            app.world().resource::<LevelResults>().0.unwrap().outcome(),
            LevelOutcome::Defeat
        );
        assert_eq!(
            app.world().resource::<BestRatings>().get(Difficulty::Easy),
            Some(LevelRating::Partial)
        );
        assert!(results_text(&mut app).contains("Best this session: Partial success"));
        assert_eq!(
            app.world()
                .resource::<BestRatings>()
                .get(Difficulty::Normal),
            Some(LevelRating::Full)
        );
    }

    #[test]
    fn displayed_health_percent_stays_on_the_rating_side_of_its_threshold() {
        let mut app = flow_app();
        let crystal = app
            .world_mut()
            .query_filtered::<Entity, With<Crystal>>()
            .single(app.world())
            .unwrap();
        // 49.5% remaining would round up to "50% remaining" while still rating as a low success.
        app.world_mut().write_message(Damage {
            target: crystal,
            amount: 50.5,
        });
        app.advance_by(Duration::from_secs(5));

        assert_eq!(
            app.world().resource::<LevelResults>().0.unwrap().rating(),
            Some(LevelRating::Low)
        );
        let text = results_text(&mut app);
        assert!(text.contains("49% remaining"), "got: {text}");
        assert!(text.contains("Rating: Low success"));
    }

    fn results_text(app: &mut App) -> String {
        let world = app.world_mut();

        world
            .query_filtered::<&Text, With<ResultsText>>()
            .single(world)
            .unwrap()
            .0
            .clone()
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

    fn key(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }

    fn pause_menu_count(app: &mut App) -> usize {
        let world = app.world_mut();

        world
            .query_filtered::<Entity, With<PauseMenu>>()
            .iter(world)
            .count()
    }

    #[test]
    fn escape_opens_the_pause_menu_and_freezes_the_level() {
        let mut app = flow_app();

        key(&mut app, KeyCode::Escape);

        assert!(app.world().resource::<LevelPaused>().0);
        assert_eq!(pause_menu_count(&mut app), 1);

        let elapsed_when_paused = app.world().resource::<LevelClock>().elapsed();
        app.advance_by(Duration::from_secs(1));
        assert_eq!(
            app.world().resource::<LevelClock>().elapsed(),
            elapsed_when_paused
        );

        key(&mut app, KeyCode::Escape);

        assert!(!app.world().resource::<LevelPaused>().0);
        assert_eq!(pause_menu_count(&mut app), 0);
    }

    #[test]
    fn escape_freezes_the_level_on_the_very_frame_it_is_pressed() {
        let mut app = flow_app();
        let elapsed_before_pausing = app.world().resource::<LevelClock>().elapsed();

        key(&mut app, KeyCode::Escape);

        assert_eq!(
            app.world().resource::<LevelClock>().elapsed(),
            elapsed_before_pausing
        );
    }

    #[test]
    fn escape_closes_an_open_cargo_chooser_instead_of_pausing() {
        let mut app = flow_app();
        let chooser = app.world_mut().spawn(ShipmentSelection::default()).id();

        key(&mut app, KeyCode::Escape);

        assert!(!app.world().resource::<LevelPaused>().0);
        assert_eq!(pause_menu_count(&mut app), 0);
        assert!(app.world().get_entity(chooser).is_ok());

        app.world_mut()
            .entity_mut(chooser)
            .remove::<ShipmentSelection>();
        key(&mut app, KeyCode::Escape);

        assert!(app.world().resource::<LevelPaused>().0);
        assert_eq!(pause_menu_count(&mut app), 1);
    }

    #[test]
    fn opening_the_pause_menu_cancels_an_in_progress_placement() {
        let mut app = flow_app();
        app.insert_resource(Placement::Placing {
            defender: "example".to_owned(),
        });

        key(&mut app, KeyCode::Escape);

        assert_eq!(*app.world().resource::<Placement>(), Placement::Idle);
    }

    #[test]
    fn retrying_from_the_pause_menu_restarts_the_level_cleanly() {
        let mut app = flow_app();
        app.advance_by(Duration::from_secs(2));
        assert_ne!(
            app.world().resource::<LevelClock>().elapsed(),
            Duration::ZERO
        );

        key(&mut app, KeyCode::Escape);
        let button = app.world_mut().spawn(MenuAction::Retry).id();
        app.world_mut().trigger(Activate { entity: button });

        // One update moves InLevel to the no-UI Restarting state, the next applies the reset.
        app.update();
        assert_eq!(state(&app), GameState::Restarting);
        app.update();
        assert_eq!(state(&app), GameState::InLevel);

        // The clock resets to zero before ticking once in the same frame.
        assert_eq!(app.world().resource::<LevelClock>().elapsed(), STEP);
        assert!(!app.world().resource::<LevelPaused>().0);
        assert_eq!(pause_menu_count(&mut app), 0);
    }

    #[test]
    fn quitting_from_the_pause_menu_returns_to_the_menu() {
        let mut app = flow_app();

        key(&mut app, KeyCode::Escape);
        let button = app.world_mut().spawn(MenuAction::Quit).id();
        app.world_mut().trigger(Activate { entity: button });
        app.update();

        assert_eq!(state(&app), GameState::Menu);
        assert!(!app.world().resource::<LevelPaused>().0);
        assert_eq!(pause_menu_count(&mut app), 0);
    }

    #[test]
    fn retrying_from_the_results_screen_restarts_the_level() {
        let mut app = flow_app();
        app.advance_by(Duration::from_secs(5));
        assert_eq!(state(&app), GameState::Results);

        let button = app.world_mut().spawn(MenuAction::Retry).id();
        app.world_mut().trigger(Activate { entity: button });

        app.update();
        assert_eq!(state(&app), GameState::Restarting);
        app.update();
        assert_eq!(state(&app), GameState::InLevel);
        // The clock resets to zero before ticking once in the same frame.
        assert_eq!(app.world().resource::<LevelClock>().elapsed(), STEP);
    }
}
