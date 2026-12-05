//! Shipments: the farmer hands selected goods to the peddler and gets paid on his return.
//!
//! Uses trade prices and inventory for the departure quote. A [`PeddlerTrip`] on the level's
//! peddler carries the recipient and agreed payment until the component timer finishes in React.
//! `S` and a left click on the peddler both trigger [`OpenShipment`]; mesh picking provides the
//! click and the peddler's [`Hovered`] state, which, with his trip, selects his shared material.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::time::Duration;

use bevy::ecs::system::SystemParam;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use serde::Deserialize;

use crate::farmer::Farmer;
use crate::game::{GameSet, GameState, LevelClock, LevelPaused, LevelStatus, Timeline};
use crate::level::validate::{LevelError, LevelValue, Validate};
use crate::map::{PEDDLER_COLOR, Peddler};
use crate::mechanics::Phase;
use crate::mechanics::inventory::Inventory;
use crate::mechanics::timer::{TimerFinished, TimerPlugin};
use crate::mechanics::trade::{Gold, Trade};
use crate::recruiting::Placement;

/// How long the panel explains why an away peddler cannot be asked for a shipment.
const AWAY_NOTICE_DURATION: Duration = Duration::from_secs(3);

/// Travel time for shipments dispatched in this level.
#[derive(Resource, Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeddlerConfig {
    #[serde(with = "humantime_serde")]
    pub trip_duration: Duration,
}

impl PeddlerConfig {
    fn outlasts_level(&self, remaining: Duration, step: Duration) -> bool {
        // Both the return and the outcome happen on fixed ticks, not between them.
        self.trip_duration.as_nanos().div_ceil(step.as_nanos())
            > remaining.as_nanos().div_ceil(step.as_nanos())
    }
}

impl Validate for PeddlerConfig {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.trip_duration
            .positive(&format!("{field}.trip_duration"))
    }
}

/// An outstanding sale; its price is fixed at departure.
#[derive(Component, Deref, DerefMut)]
pub struct PeddlerTrip {
    #[deref]
    timer: Timer,
    recipient: Entity,
    payment: u32,
}

/// Editable cargo. A zero quantity is a visible row, not part of the shipment.
#[derive(Component, Default)]
pub(crate) struct ShipmentSelection {
    rows: BTreeMap<String, u32>,
    focus: Option<String>,
    confirm_late: bool,
}

impl ShipmentSelection {
    fn include_owned_goods(&mut self, trade: &Trade, inventory: &Inventory) {
        for (item, _) in inventory.iter() {
            if trade.buys.contains_key(item) && !self.rows.contains_key(item) {
                self.rows.insert(item.to_owned(), 0);
            }
        }

        if self.focus.is_none() {
            self.focus = self.rows.keys().next().cloned();
        }
    }

    fn edit(&mut self, keys: &ButtonInput<KeyCode>, inventory: &Inventory) {
        let Some(focus) = &self.focus else {
            return;
        };

        if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::ArrowUp) {
            let index = self
                .rows
                .keys()
                .position(|id| id == focus)
                .unwrap_or_default();
            let row = if keys.just_pressed(KeyCode::ArrowDown) {
                (index + 1) % self.rows.len()
            } else {
                (index + self.rows.len() - 1) % self.rows.len()
            };

            self.focus = self.rows.keys().nth(row).cloned();

            return;
        }

        let count = self.rows.get_mut(focus).expect("focused good has a row");

        if keys.just_pressed(KeyCode::ArrowLeft) {
            *count = count.saturating_sub(1);
            self.confirm_late = false;
        } else if keys.just_pressed(KeyCode::ArrowRight) && *count < inventory.count(focus) {
            *count += 1;
            self.confirm_late = false;
        }
    }

    fn cargo(&self) -> BTreeMap<String, u32> {
        self.rows
            .iter()
            .filter(|(_, n)| **n > 0)
            .map(|(id, n)| (id.clone(), *n))
            .collect()
    }
}

#[derive(Component)]
struct ShipmentText;

/// Asks the present peddler for the cargo chooser; while he is away, the panel explains why not.
#[derive(Event, Debug)]
pub struct OpenShipment;

/// Until when the shipment panel explains that the away peddler cannot take cargo.
#[derive(Resource, Default)]
struct AwayNotice {
    until: Duration,
}

/// The peddler's shared materials, so hovering him or sending him away never creates one.
#[derive(Resource)]
struct PeddlerLooks {
    present: Handle<StandardMaterial>,
    present_hovered: Handle<StandardMaterial>,
    away: Handle<StandardMaterial>,
    away_hovered: Handle<StandardMaterial>,
}

impl PeddlerLooks {
    fn get(&self, away: bool, hovered: bool) -> &Handle<StandardMaterial> {
        match (away, hovered) {
            (false, false) => &self.present,
            (false, true) => &self.present_hovered,
            (true, false) => &self.away,
            (true, true) => &self.away_hovered,
        }
    }
}

impl FromWorld for PeddlerLooks {
    fn from_world(world: &mut World) -> Self {
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        // The hover glow says "clickable"; the faded body marks his empty stall while he is away.
        let glow = LinearRgba::from(PEDDLER_COLOR) * 4.0;
        let mut look = |alpha: f32, emissive: LinearRgba| {
            materials.add(StandardMaterial {
                base_color: PEDDLER_COLOR.with_alpha(alpha),
                emissive,
                alpha_mode: if alpha < 1.0 {
                    AlphaMode::Blend
                } else {
                    AlphaMode::Opaque
                },
                ..default()
            })
        };

        Self {
            present: look(1.0, LinearRgba::BLACK),
            present_hovered: look(1.0, glow),
            away: look(0.25, LinearRgba::BLACK),
            away_hovered: look(0.45, glow),
        }
    }
}

/// Whether a left click on the peddler would ask him for a shipment; hiring keeps left clicks.
#[derive(SystemParam)]
struct PeddlerClicks<'w> {
    placement: Res<'w, Placement>,
    status: Res<'w, LevelStatus>,
    paused: Res<'w, LevelPaused>,
}

impl PeddlerClicks<'_> {
    fn enabled(&self) -> bool {
        *self.placement == Placement::Idle && *self.status == LevelStatus::Running && !self.paused.0
    }
}

/// Handles cargo selection, dispatch and settlement.
pub struct PeddlerPlugin;

impl Plugin for PeddlerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(TimerPlugin::<PeddlerTrip>::default())
            .init_resource::<AwayNotice>()
            .init_resource::<PeddlerLooks>()
            .configure_sets(Update, GameSet::Input.run_if(field_input_enabled))
            .add_observer(watch_peddler_hover)
            .add_observer(click_peddler)
            .add_observer(open_shipment)
            .add_systems(OnEnter(GameState::InLevel), spawn_shipment_text)
            .add_systems(Update, shipment_input.in_set(GameSet::CargoInput))
            .add_systems(
                Update,
                (show_shipment, show_peddler).in_set(GameSet::Presentation),
            )
            .add_systems(FixedUpdate, settle_returns.in_set(Phase::React));
    }
}

fn field_input_enabled(
    keys: Res<ButtonInput<KeyCode>>,
    chooser: Query<(), With<ShipmentSelection>>,
    available: Query<(), (With<Peddler>, Without<PeddlerTrip>)>,
) -> bool {
    chooser.is_empty() && (!keys.just_pressed(KeyCode::KeyS) || available.is_empty())
}

fn shipment_input(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    farmer: Single<
        (
            Entity,
            &mut Inventory,
            &Gold,
            Option<&mut ShipmentSelection>,
        ),
        With<Farmer>,
    >,
    peddler: Single<(Entity, &Trade, Has<PeddlerTrip>), With<Peddler>>,
    config: Res<PeddlerConfig>,
    clock: Res<LevelClock>,
    timeline: Res<Timeline>,
    fixed: Res<Time<Fixed>>,
) {
    let (seller, mut inventory, gold, selection) = farmer.into_inner();
    let (trader, trade, away) = *peddler;

    let Some(mut selection) = selection else {
        if keys.just_pressed(KeyCode::KeyS) {
            commands.trigger(OpenShipment);
        }

        return;
    };

    if keys.just_pressed(KeyCode::Escape) || away {
        commands.entity(seller).remove::<ShipmentSelection>();

        return;
    }

    selection.include_owned_goods(trade, &inventory);
    selection.edit(&keys, &inventory);

    if !keys.just_pressed(KeyCode::Enter) {
        return;
    }

    let cargo = selection.cargo();
    let Some(payment) = trade.quote_shipment(&inventory, &cargo) else {
        return;
    };

    if gold.credited(payment).is_none() {
        return;
    }

    if config.outlasts_level(
        timeline.length.saturating_sub(clock.elapsed()),
        fixed.timestep(),
    ) && !selection.confirm_late
    {
        selection.confirm_late = true;

        return;
    }

    if inventory.take_exact(&cargo) {
        commands.entity(trader).insert(PeddlerTrip {
            timer: Timer::new(config.trip_duration, TimerMode::Once),
            recipient: seller,
            payment,
        });
        commands.entity(seller).remove::<ShipmentSelection>();
    }
}

fn settle_returns(
    mut commands: Commands,
    mut returns: MessageReader<TimerFinished<PeddlerTrip>>,
    mut trips: Query<&mut PeddlerTrip>,
    mut purses: Query<&mut Gold>,
) {
    for arrival in returns.read() {
        let Ok(mut trip) = trips.get_mut(arrival.entity) else {
            continue;
        };

        if let Ok(mut purse) = purses.get_mut(trip.recipient)
            && let Some(paid) = purse.credited(std::mem::take(&mut trip.payment))
        {
            *purse = paid;
        }

        commands.entity(arrival.entity).remove::<PeddlerTrip>();
    }
}

fn watch_peddler_hover(add: On<Add<Peddler>>, mut commands: Commands) {
    commands.entity(add.entity).insert(Hovered::default());
}

/// Left press rather than click: a click fires on release, after a hiring press on the same spot
/// has already placed the defender and ended placement.
fn click_peddler(
    press: On<PointerPress>,
    mut commands: Commands,
    peddlers: Query<(), With<Peddler>>,
    clicks: PeddlerClicks,
) {
    if press.button != PointerButton::Primary
        || !peddlers.contains(press.entity)
        || !clicks.enabled()
    {
        return;
    }

    commands.trigger(OpenShipment);
}

fn open_shipment(
    _: On<OpenShipment>,
    mut commands: Commands,
    farmer: Single<(Entity, &Inventory, Has<ShipmentSelection>), With<Farmer>>,
    peddler: Single<(&Trade, Has<PeddlerTrip>), With<Peddler>>,
    time: Res<Time>,
    mut notice: ResMut<AwayNotice>,
    mut placement: ResMut<Placement>,
) {
    let (seller, inventory, choosing) = *farmer;
    let (trade, away) = *peddler;

    if away {
        notice.until = time.elapsed() + AWAY_NOTICE_DURATION;

        return;
    }

    if choosing {
        return;
    }

    *placement = Placement::Idle;
    let mut selection = ShipmentSelection::default();

    selection.include_owned_goods(trade, inventory);
    commands.entity(seller).insert(selection);
}

fn spawn_shipment_text(mut commands: Commands) {
    commands.spawn((
        ShipmentText,
        Text::default(),
        TextFont::from_font_size(18.0),
        Visibility::Hidden,
        BackgroundColor(Color::srgba(0.10, 0.16, 0.13, 0.94)),
        Node {
            position_type: PositionType::Absolute,
            left: px(10),
            bottom: px(10),
            padding: UiRect::all(px(10)),
            ..default()
        },
        DespawnOnExit(GameState::InLevel),
    ));
}

fn show_shipment(
    farmer: Single<(&Inventory, &Gold, Option<&ShipmentSelection>), With<Farmer>>,
    peddler: Single<(&Trade, Option<&PeddlerTrip>), With<Peddler>>,
    config: Res<PeddlerConfig>,
    clock: Res<LevelClock>,
    timeline: Res<Timeline>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    notice: Res<AwayNotice>,
    panel: Single<(&mut Text, &mut Visibility), With<ShipmentText>>,
) {
    let (mut text, mut visibility) = panel.into_inner();
    let (trade, trip) = *peddler;
    let (inventory, gold, selection) = *farmer;

    if let Some(trip) = trip {
        *visibility = Visibility::Visible;
        text.0 = format!(
            "Peddler away  |  Returns in {:.1}s with {} gold",
            trip.remaining_secs(),
            trip.payment
        );

        if time.elapsed() < notice.until {
            text.0
                .push_str("\nHe is selling downstairs and takes new cargo when he returns.");
        }

        return;
    }

    let Some(selection) = selection else {
        *visibility = Visibility::Hidden;

        return;
    };

    *visibility = Visibility::Visible;
    let mut label = String::from(
        "Peddler cargo  |  Up/Down: item   Left/Right: quantity   Enter: send   Esc: cancel\n",
    );

    for (item, amount) in &selection.rows {
        let focus = if selection.focus.as_ref() == Some(item) {
            ">"
        } else {
            " "
        };
        let _ = writeln!(
            label,
            "{focus} {item}: {amount} of {}  ({} gold each)",
            inventory.count(item),
            trade.buys[item]
        );
    }

    let cargo = selection.cargo();

    if selection.rows.is_empty() {
        label.push_str("No goods to ship.");
    } else if cargo.is_empty() {
        label.push_str("Choose a quantity.");
    } else if let Some(payment) = trade.quote_shipment(inventory, &cargo)
        && gold.credited(payment).is_some()
    {
        let _ = write!(
            label,
            "Payment on return: {payment} gold  |  Trip: {:.1}s",
            config.trip_duration.as_secs_f32()
        );
    } else {
        label.push_str("Cannot ship this selection. Revise the quantities.");
    }

    if config.outlasts_level(
        timeline.length.saturating_sub(clock.elapsed()),
        fixed.timestep(),
    ) {
        label.push_str("\nToo late to return before level end.");

        if selection.confirm_late {
            label.push_str(" Press Enter again to send anyway.");
        }
    }

    text.0 = label;
}

fn show_peddler(
    looks: Res<PeddlerLooks>,
    clicks: PeddlerClicks,
    peddler: Single<
        (
            &Hovered,
            Has<PeddlerTrip>,
            &mut MeshMaterial3d<StandardMaterial>,
        ),
        With<Peddler>,
    >,
) {
    let (hovered, away, mut material) = peddler.into_inner();
    let look = looks.get(away, hovered.get() && clicks.enabled());

    if material.0 != *look {
        material.0 = look.clone();
    }
}

#[cfg(test)]
mod tests {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::pointer::{Location, PointerId};

    use super::*;
    use crate::content::{
        Defender, Recipes,
        testing::{RecipeApp, defender},
    };
    use crate::game::{GameState, LevelOutcome, LevelStatus};
    use crate::level_flow::LevelFlowPlugin;
    use crate::map::Crystal;
    use crate::mechanics::health::Health;
    use crate::mechanics::movement::Bounds;
    use crate::recruiting::{BeginPlacement, PlaceDefender, RecruitingPlugin};
    use crate::stage::CursorGround;
    use crate::testing::{STEP, TestApp};
    use crate::waves::WaveScript;

    fn setup() -> (App, Entity, Entity) {
        let mut app = App::level();
        let mut inventory = Inventory::default();
        inventory.add("a", 3);
        inventory.add("seed", 1);
        let seller = app
            .world_mut()
            .spawn((Farmer, inventory, Gold::new(1)))
            .id();
        let trader = app
            .world_mut()
            .spawn((
                Peddler,
                Trade {
                    buys: [("a".into(), 5)].into(),
                    ..default()
                },
                Visibility::Inherited,
                DespawnOnExit(GameState::InLevel),
            ))
            .id();

        app.add_plugins(PeddlerPlugin)
            .init_resource::<Placement>()
            .insert_resource(PeddlerConfig {
                trip_duration: STEP * 4,
            })
            .insert_resource(Timeline {
                length: Duration::from_secs(240),
                sell_window: Duration::from_secs(30),
            })
            .enter(GameState::InLevel);

        (app, seller, trader)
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

    fn press(app: &mut App, entity: Entity, button: PointerButton) {
        let location = Location {
            target: NormalizedRenderTarget::None {
                width: 1,
                height: 1,
            },
            position: Vec2::ZERO,
        };

        app.world_mut().trigger(PointerPress {
            entity,
            pointer: Pointer::new(PointerId::Mouse, location),
            button,
            hit: HitData::new(Entity::PLACEHOLDER, 1.0, None, None),
            count: 1,
        });
        app.update();
    }

    fn panel(app: &mut App) -> String {
        let world = app.world_mut();

        world
            .query_filtered::<&Text, With<ShipmentText>>()
            .single(world)
            .unwrap()
            .0
            .clone()
    }

    fn select_two(app: &mut App) {
        key(app, KeyCode::KeyS);
        key(app, KeyCode::ArrowRight);
        key(app, KeyCode::ArrowRight);
    }

    #[test]
    fn selected_goods_leave_at_departure_and_pay_once_on_return() {
        let (mut app, seller, trader) = setup();
        select_two(&mut app);
        key(&mut app, KeyCode::Enter);

        let inventory = app.world().get::<Inventory>(seller).unwrap();
        assert_eq!((inventory.count("a"), inventory.count("seed")), (1, 1));
        assert_eq!(app.world().get::<Gold>(seller).unwrap().amount(), 1);
        assert!(app.world().get::<PeddlerTrip>(trader).is_some());

        key(&mut app, KeyCode::KeyS);
        assert!(app.world().get::<ShipmentSelection>(seller).is_none());
        app.advance_by(STEP * 2);
        assert_eq!(app.world().get::<Gold>(seller).unwrap().amount(), 1);
        app.advance_by(STEP);
        assert_eq!(app.world().get::<Gold>(seller).unwrap().amount(), 11);
        assert!(app.world().get::<PeddlerTrip>(trader).is_none());
        app.advance_by(STEP * 4);
        assert_eq!(app.world().get::<Gold>(seller).unwrap().amount(), 11);
    }

    #[test]
    fn stale_quantity_stays_editable_and_escape_cancels() {
        let (mut app, seller, trader) = setup();
        select_two(&mut app);
        let mut inventory = app.world_mut().get_mut::<Inventory>(seller).unwrap();
        inventory.take("a");
        inventory.take("a");
        key(&mut app, KeyCode::Enter);

        assert!(app.world().get::<PeddlerTrip>(trader).is_none());
        assert!(app.world().get::<ShipmentSelection>(seller).is_some());
        key(&mut app, KeyCode::Escape);
        assert!(app.world().get::<ShipmentSelection>(seller).is_none());
        assert_eq!(app.world().get::<Inventory>(seller).unwrap().count("a"), 1);
    }

    #[test]
    fn empty_cargo_is_not_sent_and_each_good_can_be_selected() {
        let (mut app, seller, trader) = setup();
        app.world_mut()
            .get_mut::<Inventory>(seller)
            .unwrap()
            .add("b", 1);
        app.world_mut()
            .get_mut::<Trade>(trader)
            .unwrap()
            .buys
            .insert("b".into(), 2);

        key(&mut app, KeyCode::KeyS);
        key(&mut app, KeyCode::Enter);
        assert!(app.world().get::<PeddlerTrip>(trader).is_none());
        key(&mut app, KeyCode::ArrowDown);
        key(&mut app, KeyCode::ArrowRight);
        key(&mut app, KeyCode::ArrowUp);
        key(&mut app, KeyCode::ArrowRight);
        key(&mut app, KeyCode::Enter);

        let inv = app.world().get::<Inventory>(seller).unwrap();
        assert_eq!(
            (inv.count("a"), inv.count("b"), inv.count("seed")),
            (2, 0, 1)
        );
        assert_eq!(app.world().get::<PeddlerTrip>(trader).unwrap().payment, 7);
    }

    #[test]
    fn late_dispatch_warns_before_committing_any_cargo() {
        let (mut app, seller, trader) = setup();
        select_two(&mut app);
        app.world_mut().resource_mut::<Timeline>().length =
            app.world().resource::<LevelClock>().elapsed() + STEP * 2;
        key(&mut app, KeyCode::Enter);

        assert!(
            app.world()
                .get::<ShipmentSelection>(seller)
                .unwrap()
                .confirm_late
        );
        assert!(app.world().get::<PeddlerTrip>(trader).is_none());
        assert_eq!(app.world().get::<Inventory>(seller).unwrap().count("a"), 3);
        key(&mut app, KeyCode::Enter);
        assert!(app.world().get::<PeddlerTrip>(trader).is_some());
    }

    #[test]
    fn chooser_cancels_placement_and_captures_field_input_without_pausing() {
        let (mut app, _, _) = setup();
        #[derive(Resource, Default)]
        struct FieldTicks(u32);
        app.init_resource::<FieldTicks>().add_systems(
            Update,
            (|mut ticks: ResMut<FieldTicks>| ticks.0 += 1).in_set(GameSet::Input),
        );
        app.insert_resource(Placement::Placing {
            defender: "one".into(),
        });
        let before = app.world().resource::<LevelClock>().elapsed();
        key(&mut app, KeyCode::KeyS);
        app.update();
        key(&mut app, KeyCode::Escape);

        assert_eq!(*app.world().resource::<Placement>(), Placement::Idle);
        assert_eq!(app.world().resource::<FieldTicks>().0, 0);
        assert!(app.world().resource::<LevelClock>().elapsed() > before);
        app.update();
        assert_eq!(app.world().resource::<FieldTicks>().0, 1);
    }

    #[test]
    fn final_tick_pays_before_outcome() {
        let (mut app, seller, _) = setup();
        app.add_plugins(LevelFlowPlugin)
            .init_resource::<WaveScript>();
        app.world_mut().spawn((Crystal, Health::new(1.0)));
        select_two(&mut app);
        // The authored deadline falls between ticks; the trip still arrives on the outcome tick.
        let due = app.world().resource::<LevelClock>().elapsed() + STEP * 5;
        app.world_mut().resource_mut::<Timeline>().length = due - Duration::from_millis(1);
        key(&mut app, KeyCode::Enter);
        app.advance_by(STEP * 4);

        assert_eq!(
            *app.world().resource::<LevelStatus>(),
            LevelStatus::Ended(LevelOutcome::Victory)
        );
        assert_eq!(app.world().get::<Gold>(seller).unwrap().amount(), 11);
    }

    #[test]
    fn pressing_ship_while_away_does_not_swallow_field_input() {
        let (mut app, _, _) = setup();
        select_two(&mut app);
        key(&mut app, KeyCode::Enter);
        #[derive(Resource, Default)]
        struct FieldAction(bool);
        app.init_resource::<FieldAction>().add_systems(
            Update,
            (|keys: Res<ButtonInput<KeyCode>>, mut action: ResMut<FieldAction>| {
                action.0 = keys.just_pressed(KeyCode::KeyG);
            })
            .in_set(GameSet::Input),
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyG);
        key(&mut app, KeyCode::KeyS);
        assert!(app.world().resource::<FieldAction>().0);
    }

    #[test]
    fn recruitment_is_blocked_while_peddler_is_away() {
        let (mut app, seller, trader) = setup();
        select_two(&mut app);
        key(&mut app, KeyCode::Enter);

        app.add_plugins(RecruitingPlugin)
            .init_resource::<CursorGround>()
            .insert_resource(Bounds::square(9.5))
            .with_recipes(Recipes {
                defenders: [("guard".into(), defender(2.0))].into(),
                ..default()
            });
        app.world_mut()
            .get_mut::<Trade>(trader)
            .unwrap()
            .sells
            .insert("guard".into(), 1);

        app.world_mut().trigger(BeginPlacement);
        assert_eq!(*app.world().resource::<Placement>(), Placement::Idle);

        app.insert_resource(Placement::Placing {
            defender: "guard".into(),
        });
        app.world_mut().trigger(PlaceDefender {
            position: Vec2::ZERO,
        });
        app.world_mut().flush();

        assert_eq!(app.world().get::<Gold>(seller).unwrap().amount(), 1);
        assert_eq!(
            app.world_mut()
                .query::<&Defender>()
                .iter(app.world())
                .count(),
            0
        );
    }

    #[test]
    fn unfinished_shipment_never_pays_on_replay() {
        let (mut app, seller, trader) = setup();
        select_two(&mut app);
        key(&mut app, KeyCode::Enter);
        app.enter(GameState::Results)
            .enter(GameState::InLevel)
            .advance_by(STEP * 8);

        assert!(app.world().get_entity(trader).is_err());
        assert_eq!(app.world().get::<Gold>(seller).unwrap().amount(), 1);
    }

    #[test]
    fn left_press_on_the_peddler_opens_the_same_chooser_as_s() {
        let (mut app, seller, trader) = setup();
        app.insert_resource(Placement::Placing {
            defender: "guard".into(),
        });
        press(&mut app, trader, PointerButton::Primary);
        assert!(app.world().get::<ShipmentSelection>(seller).is_none());

        app.insert_resource(Placement::Idle);
        press(&mut app, seller, PointerButton::Primary);
        press(&mut app, trader, PointerButton::Secondary);
        assert!(app.world().get::<ShipmentSelection>(seller).is_none());

        press(&mut app, trader, PointerButton::Primary);
        let clicked = app.world().get::<ShipmentSelection>(seller).unwrap();
        let clicked = (clicked.rows.clone(), clicked.focus.clone());
        key(&mut app, KeyCode::Escape);
        key(&mut app, KeyCode::KeyS);
        let keyed = app.world().get::<ShipmentSelection>(seller).unwrap();
        assert_eq!(clicked, (keyed.rows.clone(), keyed.focus.clone()));
        assert_eq!(clicked.1.as_deref(), Some("a"));

        key(&mut app, KeyCode::Escape);
        press(&mut app, trader, PointerButton::Primary);
        key(&mut app, KeyCode::ArrowRight);
        key(&mut app, KeyCode::Enter);
        assert!(app.world().get::<PeddlerTrip>(trader).is_some());
    }

    #[test]
    fn pressing_the_away_peddler_explains_his_return_instead_of_opening() {
        let (mut app, seller, trader) = setup();
        app.world_mut()
            .resource_mut::<PeddlerConfig>()
            .trip_duration = AWAY_NOTICE_DURATION * 2;
        select_two(&mut app);
        key(&mut app, KeyCode::Enter);
        let away = panel(&mut app);
        assert!(away.starts_with("Peddler away  |  Returns in"));
        assert!(!away.contains("selling downstairs"));

        press(&mut app, trader, PointerButton::Primary);
        assert!(app.world().get::<ShipmentSelection>(seller).is_none());
        let asked = panel(&mut app);
        assert!(asked.starts_with("Peddler away  |  Returns in"));
        assert!(asked.contains("takes new cargo when he returns"));

        app.advance_by(AWAY_NOTICE_DURATION);
        assert!(!panel(&mut app).contains("selling downstairs"));
        assert!(app.world().get::<PeddlerTrip>(trader).is_some());
    }

    #[test]
    fn clicking_the_peddler_while_paused_does_not_open_the_chooser() {
        let (mut app, seller, trader) = setup();
        app.insert_resource(LevelPaused(true));

        press(&mut app, trader, PointerButton::Primary);

        assert!(app.world().get::<ShipmentSelection>(seller).is_none());
    }

    #[test]
    fn peddler_glows_under_the_cursor_only_while_a_click_would_reach_him() {
        let (mut app, _, trader) = setup();
        app.world_mut()
            .entity_mut(trader)
            .insert((MeshMaterial3d::<StandardMaterial>::default(), Hovered(true)));
        let looks = app.world().resource::<PeddlerLooks>();
        let (present, hovered) = (looks.present.clone(), looks.present_hovered.clone());
        let material = |app: &App| {
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(trader)
                .unwrap()
                .0
                .clone()
        };
        app.update();
        assert_eq!(material(&app), hovered);

        app.insert_resource(Placement::Placing {
            defender: "guard".into(),
        });
        app.update();
        assert_eq!(material(&app), present);
    }
}
