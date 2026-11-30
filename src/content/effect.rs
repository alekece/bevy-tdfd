//! Effects: temporary changes to a stat, authored in recipes and spells.
//!
//! Applying an [`Effect`] spawns a keyed modifier entity on the target's matching
//! [`Stat`](crate::mechanics::stat::Stat), which expires with its `Lifetime`. Applying the same key
//! again refreshes the effect instead of stacking it.

use std::time::Duration;

use bevy::prelude::*;
use serde::Deserialize;

use crate::level::validate::{LevelError, LevelValue, Validate};
use crate::mechanics::growth::GrowthRate;
use crate::mechanics::mana::ManaRegeneration;
use crate::mechanics::melee::MeleeDamage;
use crate::mechanics::movement::MoveSpeed;
use crate::mechanics::stat::{ModifierKey, ModifierOf, Multiplier};
use crate::mechanics::timer::Lifetime;

/// The largest multiplier an effect may have, so scaled durations and stats stay representable.
const MAX_MULTIPLIER: f32 = 100.0;

/// A stat an effect can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum StatKind {
    GrowthRate,
    ManaRegeneration,
    MoveSpeed,
    MeleeDamage,
}

/// Multiplies a stat for a while.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    pub stat: StatKind,
    pub multiplier: f32,
    #[serde(with = "humantime_serde")]
    pub duration: Duration,
}

impl Effect {
    /// Applies the effect to `target`, replacing any live effect with the same `key`.
    pub fn apply(&self, commands: &mut Commands, target: Entity, key: &str) {
        match self.stat {
            StatKind::GrowthRate => self.spawn::<GrowthRate>(commands, target, key),
            StatKind::ManaRegeneration => self.spawn::<ManaRegeneration>(commands, target, key),
            StatKind::MoveSpeed => self.spawn::<MoveSpeed>(commands, target, key),
            StatKind::MeleeDamage => self.spawn::<MeleeDamage>(commands, target, key),
        }
    }

    fn spawn<S: Send + Sync + 'static>(&self, commands: &mut Commands, target: Entity, key: &str) {
        commands.spawn((
            Name::new(format!("Effect {key}")),
            ModifierOf(target),
            ModifierKey(key.to_owned()),
            Multiplier::<S>::new(self.multiplier),
            Lifetime::new(self.duration),
        ));
    }
}

impl Validate for Effect {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        let multiplier = format!("{field}.multiplier");

        self.multiplier.positive(&multiplier)?;

        if self.multiplier > MAX_MULTIPLIER {
            return Err(LevelError::TooLarge {
                field: multiplier,
                max: MAX_MULTIPLIER,
            });
        }

        self.duration.positive(&format!("{field}.duration"))
    }
}
