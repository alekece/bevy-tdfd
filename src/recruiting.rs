//! Recruiting: buying defenders from the peddler and placing them.
//!
//! `K` starts placing the first defender the peddler's [`Trade`] sells, if the farmer's [`Gold`]
//! affords it, and cancels a placement in progress. A left click on the field triggers
//! [`PlaceDefender`]: the spot must be within movement's [`Bounds`] and the new guard area must not
//! overlap another [`Guard`]'s; the farmer's gold is then spent and the defender recipe spawned.
//! Presentation reads [`Placement`] and uses the same [`GuardAreas::fits`] verdict as the click.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::content::{RecipeVisuals, Recipes};
use crate::farmer::Farmer;
use crate::game::{GameSet, GameState};
use crate::map::Peddler;
use crate::mechanics::guard::{Guard, GuardArea};
use crate::mechanics::movement::{Bounds, Home};
use crate::mechanics::trade::{Gold, Trade};
use crate::peddler::{PeddlerTrip, ShipmentSelection};
use crate::stage::CursorGround;

/// Whether the player is choosing where to place a defender.
#[derive(Resource, Debug, Clone, PartialEq, Eq, Default)]
pub enum Placement {
    #[default]
    Idle,
    /// Waiting for a click to place the defender recipe `defender`.
    Placing { defender: String },
}

/// Starts placing the first defender for sale.
#[derive(Event, Debug)]
pub struct BeginPlacement;

/// Places the defender being placed at a point on the ground.
#[derive(Event, Debug)]
pub struct PlaceDefender {
    /// Position on the ground plane, in world units.
    pub position: Vec2,
}

/// The guard areas already on the field.
#[derive(SystemParam)]
pub(crate) struct GuardAreas<'w, 's> {
    bounds: Res<'w, Bounds>,
    guards: Query<'w, 's, (&'static Guard, &'static Home)>,
}

impl GuardAreas<'_, '_> {
    /// Whether a guard with an area of `radius` fits at `position`.
    pub(crate) fn fits(&self, position: Vec2, radius: f32) -> bool {
        let area = GuardArea {
            center: position,
            radius,
        };

        self.bounds.contains(position)
            && !self
                .guards
                .iter()
                .any(|(guard, home)| guard.area(home.0).overlaps(area))
    }
}

/// Sells and places defenders.
pub struct RecruitingPlugin;

impl Plugin for RecruitingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Placement>()
            .add_observer(begin_placement)
            .add_observer(place_defender)
            .add_systems(OnEnter(GameState::InLevel), reset_placement)
            .add_systems(
                Update,
                (request_placement, place_on_click).in_set(GameSet::Input),
            );
    }
}

fn reset_placement(mut placement: ResMut<Placement>) {
    *placement = Placement::Idle;
}

/// `K`: start or cancel placing a defender.
fn request_placement(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut placement: ResMut<Placement>,
) {
    if !keys.just_pressed(KeyCode::KeyK) {
        return;
    }

    if *placement == Placement::Idle {
        commands.trigger(BeginPlacement);
    } else {
        *placement = Placement::Idle;
        info!("Placement cancelled");
    }
}

fn begin_placement(
    _: On<BeginPlacement>,
    gold: Single<&Gold, (With<Farmer>, Without<ShipmentSelection>)>,
    trade: Single<&Trade, (With<Peddler>, Without<PeddlerTrip>)>,
    mut placement: ResMut<Placement>,
) {
    let Some((defender, price)) = trade.sells.iter().next() else {
        info!("The peddler has no defender for sale");

        return;
    };

    if gold.amount() < *price {
        info!("Not enough gold to recruit a {defender}");

        return;
    }

    *placement = Placement::Placing {
        defender: defender.clone(),
    };
    info!("Choose a position with left click; press K to cancel");
}

fn place_on_click(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    cursor: Res<CursorGround>,
    placement: Res<Placement>,
) {
    if *placement == Placement::Idle || !mouse.just_pressed(MouseButton::Left) {
        return;
    }

    if let Some(position) = cursor.0 {
        commands.trigger(PlaceDefender { position });
    }
}

fn place_defender(
    event: On<PlaceDefender>,
    mut commands: Commands,
    mut gold: Single<&mut Gold, (With<Farmer>, Without<ShipmentSelection>)>,
    trade: Single<&Trade, (With<Peddler>, Without<PeddlerTrip>)>,
    recipes: Res<Recipes>,
    visuals: Res<RecipeVisuals>,
    mut placement: ResMut<Placement>,
    areas: GuardAreas,
) {
    let Placement::Placing { defender } = placement.clone() else {
        return;
    };

    let Some(radius) = recipes.defenders.get(&defender).map(|recipe| recipe.sight) else {
        warn!("Defender {defender:?} has no recipe");
        *placement = Placement::Idle;

        return;
    };

    let position = event.position;

    if !areas.fits(position, radius) {
        info!("Choose a valid position");

        return;
    }

    let price = trade.sells.get(&defender).copied().unwrap_or_default();

    if !gold.try_spend(price) {
        *placement = Placement::Idle;
        info!("Not enough gold to place a {defender}");

        return;
    }

    recipes.spawn_defender(&mut commands, &visuals, &defender, position);
    *placement = Placement::Idle;
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::time::Duration;

    use super::*;
    use crate::beds::PlantedArea;
    use crate::content::testing::{RecipeApp, defender};
    use crate::content::{Crop, Defender};
    use crate::mechanics::guard::GuardPlugin;
    use crate::mechanics::health::{Health, HealthPlugin};
    use crate::mechanics::melee::MeleePlugin;
    use crate::mechanics::movement::MovementPlugin;
    use crate::mechanics::targeting::{Tags, TargetingPlugin};
    use crate::stage::FIELD_HALF_SIZE;
    use crate::testing::TestApp;

    fn recruiting_app(gold: u32) -> App {
        let mut app = App::level();

        app.add_plugins((
            HealthPlugin,
            MeleePlugin,
            GuardPlugin,
            MovementPlugin,
            TargetingPlugin,
            RecruitingPlugin,
        ))
        .with_recipes(Recipes {
            defenders: BTreeMap::from([("a".to_owned(), defender(4.0))]),
            ..default()
        })
        .init_resource::<CursorGround>()
        .insert_resource(Bounds::square(FIELD_HALF_SIZE));
        app.world_mut().spawn((Farmer, Gold::new(gold)));
        app.world_mut().spawn((
            Peddler,
            Trade {
                buys: BTreeMap::new(),
                sells: BTreeMap::from([("a".to_owned(), 5)]),
            },
        ));
        app.enter(GameState::InLevel);

        app
    }

    fn gold(app: &mut App) -> u32 {
        app.world_mut()
            .query_filtered::<&Gold, With<Farmer>>()
            .single(app.world())
            .unwrap()
            .amount()
    }

    fn placing() -> Placement {
        Placement::Placing {
            defender: "a".to_owned(),
        }
    }

    fn place(app: &mut App, position: Vec2) {
        app.world_mut().trigger(BeginPlacement);
        app.world_mut().trigger(PlaceDefender { position });
        app.update();
    }

    fn defender_count(app: &mut App) -> usize {
        app.world_mut()
            .query_filtered::<Entity, With<Defender>>()
            .iter(app.world())
            .count()
    }

    #[test]
    fn overlapping_defender_areas_are_rejected_without_spending_gold() {
        let mut app = recruiting_app(10);

        place(&mut app, Vec2::ZERO);
        place(&mut app, Vec2::new(4.0, 0.0));

        assert_eq!(defender_count(&mut app), 1);
        assert_eq!(gold(&mut app), 5);
        assert_eq!(*app.world().resource::<Placement>(), placing());
    }

    #[test]
    fn placement_uses_guard_home_instead_of_transform() {
        let mut app = recruiting_app(10);
        let guard = app
            .world_mut()
            .spawn((
                Guard { radius: 3.0 },
                Home(Vec2::ZERO),
                Transform::from_xyz(2.0, 0.0, 0.0),
            ))
            .id();
        *app.world_mut().resource_mut::<Placement>() = placing();

        app.world_mut().trigger(PlaceDefender {
            position: Vec2::new(-5.0, 0.0),
        });
        app.update();

        assert_eq!(defender_count(&mut app), 0);
        assert_eq!(gold(&mut app), 10);
        assert_eq!(*app.world().resource::<Placement>(), placing());

        app.world_mut()
            .get_mut::<Transform>(guard)
            .unwrap()
            .translation
            .x = 1.0;
        app.world_mut().trigger(PlaceDefender {
            position: Vec2::new(7.5, 0.0),
        });
        app.update();

        assert_eq!(defender_count(&mut app), 1);
        assert_eq!(gold(&mut app), 5);
    }

    #[test]
    fn placement_outside_the_field_is_rejected() {
        let mut app = recruiting_app(10);

        place(&mut app, Vec2::new(FIELD_HALF_SIZE + 1.0, 0.0));

        assert_eq!(defender_count(&mut app), 0);
        assert_eq!(gold(&mut app), 10);
    }

    #[test]
    fn plants_can_be_inside_a_defenders_area() {
        let mut app = recruiting_app(5);

        app.world_mut().spawn((
            Crop,
            PlantedArea(Rect::from_center_size(Vec2::Y, Vec2::ONE)),
            Transform::from_xyz(0.0, 0.0, 1.0),
        ));
        place(&mut app, Vec2::ZERO);

        assert_eq!(defender_count(&mut app), 1);
        assert_eq!(gold(&mut app), 0);
    }

    #[test]
    fn insufficient_gold_does_not_start_placement_or_spawn_a_defender() {
        let mut app = recruiting_app(4);

        place(&mut app, Vec2::ZERO);

        assert_eq!(defender_count(&mut app), 0);
        assert_eq!(gold(&mut app), 4);
        assert_eq!(*app.world().resource::<Placement>(), Placement::Idle);
    }

    #[test]
    fn placement_resets_when_replaying_level() {
        let mut app = recruiting_app(10);
        app.world_mut().trigger(BeginPlacement);
        assert_eq!(*app.world().resource::<Placement>(), placing());

        app.enter(GameState::Results).enter(GameState::InLevel);

        assert_eq!(*app.world().resource::<Placement>(), Placement::Idle);
    }

    #[test]
    fn placed_defender_attacks_the_nearest_enemy_in_its_area() {
        let mut app = recruiting_app(5);
        let mut enemy = |x: f32| {
            app.world_mut()
                .spawn((
                    Tags::new(["enemy"]),
                    Health::new(10.0),
                    Transform::from_xyz(x, 0.0, 0.0),
                ))
                .id()
        };
        let nearest = enemy(1.5);
        let farther = enemy(2.5);
        place(&mut app, Vec2::ZERO);

        app.advance_by(Duration::from_secs(2));

        assert!(app.world().get::<Health>(nearest).unwrap().current() < 10.0);
        assert_eq!(app.world().get::<Health>(farther).unwrap().current(), 10.0);
    }
}
