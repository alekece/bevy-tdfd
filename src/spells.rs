//! Spells the farmer casts with mana.
//!
//! Owns the [`SpellsConfig`] section of the level and casting. Each spell is data: its key, mana
//! cost, cast time, radius, the [`Targets`] it affects and the [`Effect`] it applies. Pressing a
//! spell's key triggers [`Cast`], which starts casting if the farmer has the mana and is not
//! [`Busy`]: pending orders are cancelled and the farmer is busy while the [`Casting`] timer runs.
//! When it finishes, in [`Phase::React`], the mana is spent and the effect is applied to every
//! matching tagged entity within the radius of the farmer; recasting refreshes it.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::prelude::*;
use serde::Deserialize;

use crate::content::Effect;
use crate::farmer::{Busy, CancelOrders, Farmer};
use crate::game::GameSet;
use crate::level::validate::{LevelError, LevelValue, Validate};
use crate::mechanics::Phase;
use crate::mechanics::mana::Mana;
use crate::mechanics::targeting::{Tags, Targets};
use crate::mechanics::timer::{TimerFinished, TimerPlugin};

/// Spells of a level, by id.
#[derive(Resource, Debug, Clone, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct SpellsConfig(pub BTreeMap<String, Spell>);

impl SpellsConfig {
    /// Letter keys the game binds to other actions: eat, sell, recruit and restart.
    const RESERVED_KEYS: [char; 4] = ['E', 'S', 'K', 'R'];
}

impl Validate for SpellsConfig {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        let mut used_keys = BTreeMap::new();

        for (id, spell) in &self.0 {
            let spell_field = format!("{field}.{id}");

            spell.validate(&spell_field)?;

            let key = spell.key.to_ascii_uppercase();
            let used_by = if Self::RESERVED_KEYS.contains(&key) {
                Some("the game".to_owned())
            } else {
                used_keys.get(&key).map(|other| format!("{field}.{other}"))
            };

            if let Some(used_by) = used_by {
                return Err(LevelError::KeyTaken {
                    field: format!("{spell_field}.key"),
                    key: spell.key,
                    used_by,
                });
            }

            used_keys.insert(key, id);
        }

        Ok(())
    }
}

/// A spell applying an effect to the matching entities around the farmer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spell {
    /// Letter key casting the spell.
    pub key: char,
    pub mana_cost: f32,
    #[serde(with = "humantime_serde")]
    pub cast_time: Duration,
    /// Radius of the affected area around the farmer, in world units.
    pub radius: f32,
    /// Which tagged entities the effect applies to.
    pub targets: Targets,
    pub effect: Effect,
}

impl Spell {
    /// The keyboard key casting the spell, if [`Spell::key`] is a letter.
    pub fn key_code(&self) -> Option<KeyCode> {
        const LETTERS: [KeyCode; 26] = [
            KeyCode::KeyA,
            KeyCode::KeyB,
            KeyCode::KeyC,
            KeyCode::KeyD,
            KeyCode::KeyE,
            KeyCode::KeyF,
            KeyCode::KeyG,
            KeyCode::KeyH,
            KeyCode::KeyI,
            KeyCode::KeyJ,
            KeyCode::KeyK,
            KeyCode::KeyL,
            KeyCode::KeyM,
            KeyCode::KeyN,
            KeyCode::KeyO,
            KeyCode::KeyP,
            KeyCode::KeyQ,
            KeyCode::KeyR,
            KeyCode::KeyS,
            KeyCode::KeyT,
            KeyCode::KeyU,
            KeyCode::KeyV,
            KeyCode::KeyW,
            KeyCode::KeyX,
            KeyCode::KeyY,
            KeyCode::KeyZ,
        ];

        let letter = self.key.to_ascii_uppercase();

        letter
            .is_ascii_uppercase()
            .then(|| LETTERS[usize::from(letter as u8 - b'A')])
    }
}

impl Validate for Spell {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        if self.key_code().is_none() {
            return Err(LevelError::NotALetterKey {
                field: format!("{field}.key"),
                key: self.key,
            });
        }

        self.mana_cost.non_negative(&format!("{field}.mana_cost"))?;
        self.cast_time.positive(&format!("{field}.cast_time"))?;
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
    /// Id of the spell, which keys its effect so recasting refreshes it instead of stacking.
    id: String,
    /// The spell as it was when casting started.
    spell: Spell,
}

/// The farmer casts the spell with id `spell`.
#[derive(Event, Debug, Clone)]
pub struct Cast {
    pub spell: String,
}

/// Casts the farmer's spells.
pub struct SpellsPlugin;

impl Plugin for SpellsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(TimerPlugin::<Casting>::default())
            .add_observer(cast)
            .add_systems(Update, request_cast.in_set(GameSet::Input))
            .add_systems(FixedUpdate, finish_casting.in_set(Phase::React));
    }
}

/// A spell's key: cast it.
fn request_cast(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    config: Option<Res<SpellsConfig>>,
) {
    let Some(config) = config else {
        return;
    };

    for (id, spell) in &config.0 {
        if spell.key_code().is_some_and(|key| keys.just_pressed(key)) {
            commands.trigger(Cast { spell: id.clone() });
        }
    }
}

fn cast(
    cast: On<Cast>,
    mut commands: Commands,
    config: Res<SpellsConfig>,
    farmer: Single<(Entity, &Mana, Has<Busy>), With<Farmer>>,
) {
    let (farmer, mana, busy) = *farmer;

    let Some(spell) = config.0.get(&cast.spell) else {
        warn!("Unknown spell {:?}", cast.spell);

        return;
    };

    if !mana.can_spend(spell.mana_cost) {
        info!("Not enough mana for {}", cast.spell);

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
            id: cast.spell.clone(),
            spell: spell.clone(),
        },
    ));
}

fn finish_casting(
    mut commands: Commands,
    mut finished: MessageReader<TimerFinished<Casting>>,
    mut casters: Query<(&Casting, &Transform, &mut Mana)>,
    tagged: Query<(Entity, &Transform, &Tags)>,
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
        let key = format!("spell:{}", casting.id);

        for (target, target_transform, tags) in &tagged {
            if casting.spell.targets.matches(tags)
                && target_transform.translation.xz().distance(position) <= casting.spell.radius
            {
                casting.spell.effect.apply(&mut commands, target, &key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::farmer::testing::{Farm, FarmApp, GROWTH_BOOST, PLOT_A, PLOT_B, SECOND};
    use crate::mechanics::growth::GrowthRate;
    use crate::mechanics::stat::Stat;
    use crate::testing::TestApp;

    fn growth_boost() -> Cast {
        Cast {
            spell: GROWTH_BOOST.to_owned(),
        }
    }

    fn growth_rate(app: &App, crop: Entity) -> f32 {
        app.world().get::<Stat<GrowthRate>>(crop).unwrap().value()
    }

    fn cast(app: &mut App) {
        app.world_mut().trigger(growth_boost());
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
        app.world_mut().trigger(growth_boost());
        app.world_mut().flush();
        assert!(app.world().get::<Busy>(farmer).is_some());

        // A second cast is refused instead of restarting the first one.
        app.advance_by(SECOND / 2);
        app.world_mut().trigger(growth_boost());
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
