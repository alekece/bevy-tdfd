//! Spells the farmer casts with mana.
//!
//! Owns the [`SpellsConfig`] section of the level and casting. `G` ([`CastGrowthBoost`]) starts
//! casting Growth Boost if the farmer has the mana and is not [`Busy`]: pending orders are cancelled
//! and the farmer is busy while the [`Casting`] timer runs. When it finishes, in [`Phase::React`],
//! the mana is spent and the spell's [`Effect`] is applied to every crop within its radius of the
//! farmer.

use std::time::Duration;

use bevy::prelude::*;
use serde::Deserialize;

use crate::content::{Crop, Effect};
use crate::farmer::{Busy, CancelOrders, Farmer};
use crate::game::GameSet;
use crate::level::validate::{LevelError, LevelValue, Validate};
use crate::mechanics::Phase;
use crate::mechanics::mana::Mana;
use crate::mechanics::timer::{TimerFinished, TimerPlugin};

const GROWTH_BOOST: &str = "growth_boost";

/// Spell values of a level.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellsConfig {
    /// Crops around the farmer grow faster for a while.
    pub growth_boost: Spell,
}

impl Validate for SpellsConfig {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.growth_boost
            .validate(&format!("{field}.{GROWTH_BOOST}"))
    }
}

/// A spell applying an effect to the crops around the farmer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spell {
    pub mana_cost: f32,
    #[serde(with = "humantime_serde")]
    pub cast_time: Duration,
    /// Radius of the affected area around the farmer, in world units.
    pub radius: f32,
    pub effect: Effect,
}

impl Validate for Spell {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.mana_cost.non_negative(&format!("{field}.mana_cost"))?;
        self.radius.positive(&format!("{field}.radius"))?;
        self.effect.validate(&format!("{field}.effect"))
    }
}

/// The farmer is casting `spell`; it takes effect when the timer finishes.
#[derive(Component, Debug, Clone, Deref, DerefMut)]
#[component(storage = "SparseSet")]
pub struct Casting {
    #[deref]
    timer: Timer,
    spell: Spell,
    /// Recasting a spell with the same key refreshes its effect instead of stacking it.
    key: &'static str,
}

/// The farmer casts Growth Boost.
#[derive(Event, Debug)]
pub struct CastGrowthBoost;

/// Casts the farmer's spells.
pub struct SpellsPlugin;

impl Plugin for SpellsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(TimerPlugin::<Casting>::default())
            .add_observer(cast_growth_boost)
            .add_systems(Update, request_growth_boost.in_set(GameSet::Input))
            .add_systems(FixedUpdate, finish_casting.in_set(Phase::React));
    }
}

/// `G`: cast Growth Boost around the farmer.
fn request_growth_boost(mut commands: Commands, keys: Res<ButtonInput<KeyCode>>) {
    if keys.just_pressed(KeyCode::KeyG) {
        commands.trigger(CastGrowthBoost);
    }
}

fn cast_growth_boost(
    _: On<CastGrowthBoost>,
    mut commands: Commands,
    config: Res<SpellsConfig>,
    farmer: Single<(Entity, &Mana, Has<Busy>), With<Farmer>>,
) {
    let (farmer, mana, busy) = *farmer;
    let spell = &config.growth_boost;

    if !mana.can_spend(spell.mana_cost) {
        info!("Not enough mana for Growth Boost");

        return;
    }

    if busy {
        info!("The farmer is busy");

        return;
    }

    commands.entity(farmer).cancel_orders().insert((
        Busy,
        Casting {
            timer: Timer::new(spell.cast_time, TimerMode::Once),
            spell: spell.clone(),
            key: GROWTH_BOOST,
        },
    ));
}

fn finish_casting(
    mut commands: Commands,
    mut finished: MessageReader<TimerFinished<Casting>>,
    mut casters: Query<(&Casting, &Transform, &mut Mana)>,
    crops: Query<(Entity, &Transform), With<Crop>>,
) {
    for cast in finished.read() {
        let Ok((casting, transform, mut mana)) = casters.get_mut(cast.entity) else {
            continue;
        };

        commands.entity(cast.entity).remove::<(Casting, Busy)>();

        if !mana.try_spend(casting.spell.mana_cost) {
            continue;
        }

        let position = transform.translation.xz();

        for (crop, crop_transform) in &crops {
            if crop_transform.translation.xz().distance(position) <= casting.spell.radius {
                casting.spell.effect.apply(&mut commands, crop, casting.key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farmer::testing::{Farm, FarmApp, PLOT_A, PLOT_B, SECOND};
    use crate::mechanics::growth::GrowthRate;
    use crate::mechanics::stat::Stat;
    use crate::testing::TestApp;

    fn growth_rate(app: &App, crop: Entity) -> f32 {
        app.world().get::<Stat<GrowthRate>>(crop).unwrap().value()
    }

    fn cast(app: &mut App) {
        app.world_mut().trigger(CastGrowthBoost);
        app.advance_by(2 * SECOND);
    }

    #[test]
    fn growth_boost_only_accelerates_crops_in_its_area_and_spends_mana() {
        let mut farm = Farm::new(2);
        farm.farmer.mana.regeneration = 0.0;
        let mut app = farm.start();

        app.advance_by(2 * SECOND);
        app.order_at(PLOT_B).advance_by(2 * SECOND);
        let [near, far] = app.crops()[..] else {
            panic!("two crops expected");
        };
        app.order_at(PLOT_A).advance_by(SECOND);

        cast(&mut app);
        assert!((app.mana() - 6.0).abs() < 0.01);
        assert_eq!(growth_rate(&app, near), 2.0);
        assert_eq!(growth_rate(&app, far), 1.0);

        // Recasting refreshes the effect instead of stacking it.
        cast(&mut app);
        assert!((app.mana() - 2.0).abs() < 0.01);
        assert_eq!(growth_rate(&app, near), 2.0);

        // A third cast would overspend.
        cast(&mut app);
        assert!((app.mana() - 2.0).abs() < 0.01);
    }

    #[test]
    fn casting_farmer_is_busy_until_the_cast_finishes() {
        let mut farm = Farm::new(0);
        farm.farmer.mana.regeneration = 0.0;
        let mut app = farm.start();
        let farmer = app.farmer();

        // Past the planting order the level starts with.
        app.advance_by(2 * SECOND);
        app.world_mut().trigger(CastGrowthBoost);
        app.world_mut().flush();
        assert!(app.world().get::<Busy>(farmer).is_some());

        // A second cast is refused instead of restarting the first one.
        app.advance_by(SECOND / 2);
        app.world_mut().trigger(CastGrowthBoost);
        app.order_at(PLOT_B);
        app.advance_by(SECOND * 3 / 5);
        assert!(app.world().get::<Busy>(farmer).is_none());
        assert!((app.mana() - 6.0).abs() < 0.01);
        assert_eq!(
            app.world()
                .get::<Transform>(farmer)
                .unwrap()
                .translation
                .xz(),
            PLOT_A
        );
    }
}
