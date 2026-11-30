//! Shipments: the farmer hands selected goods to the peddler and gets paid on his return.
//!
//! Uses trade prices and inventory for the departure quote. A [`PeddlerTrip`] on the level's
//! peddler carries the recipient and agreed payment until the component timer finishes in React.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::time::Duration;

use bevy::prelude::*;
use serde::Deserialize;

use crate::farmer::Farmer;
use crate::game::{GameSet, GameState, LevelClock, Timeline};
use crate::level::validate::{LevelError, LevelValue, Validate};
use crate::map::Peddler;
use crate::mechanics::Phase;
use crate::mechanics::inventory::Inventory;
use crate::mechanics::timer::{TimerFinished, TimerPlugin};
use crate::mechanics::trade::{Gold, Trade};
use crate::recruiting::Placement;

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

/// Handles cargo selection, dispatch and settlement.
pub struct PeddlerPlugin;

impl Plugin for PeddlerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(TimerPlugin::<PeddlerTrip>::default())
            .configure_sets(Update, GameSet::Input.run_if(field_input_enabled))
            .add_systems(OnEnter(GameState::InLevel), spawn_shipment_text)
            .add_systems(Update, shipment_input.in_set(GameSet::CargoInput))
            .add_systems(Update, show_shipment.in_set(GameSet::Presentation))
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
    mut placement: ResMut<Placement>,
) {
    let (seller, mut inventory, gold, selection) = farmer.into_inner();
    let (trader, trade, away) = *peddler;

    let Some(mut selection) = selection else {
        if keys.just_pressed(KeyCode::KeyS) && !away {
            *placement = Placement::Idle;
            let mut selection = ShipmentSelection::default();

            selection.include_owned_goods(trade, &inventory);
            commands.entity(seller).insert(selection);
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
        commands.entity(trader).insert((
            PeddlerTrip {
                timer: Timer::new(config.trip_duration, TimerMode::Once),
                recipient: seller,
                payment,
            },
            Visibility::Hidden,
        ));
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

        commands
            .entity(arrival.entity)
            .remove::<PeddlerTrip>()
            .insert(Visibility::Inherited);
    }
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

#[cfg(test)]
mod tests {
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
}
