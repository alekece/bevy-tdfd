//! Agent recipes: the enemy and defender variants and the behaviour components they spawn with.

use std::time::Duration;

use bevy::prelude::*;
use serde::Deserialize;

use crate::content::Look;
use crate::content::visual::Visual;
use crate::game::GameState;
use crate::level::validate::{LevelError, LevelValue, Validate};
use crate::mechanics::guard::Guard;
use crate::mechanics::health::Health;
use crate::mechanics::melee::{Melee, MeleeCooldown, MeleeDamage};
use crate::mechanics::movement::{FollowPath, GroundPosition, Home, MoveSpeed, Pursue};
use crate::mechanics::stat::Stat;
use crate::mechanics::targeting::{Sight, SightAnchor, Tags, Targets};

/// How an agent moves when it has no target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum Roaming {
    /// Walks the level path.
    FollowPath,
    /// Guards the area of radius `sight` around where it was placed.
    Guard,
}

/// A melee attack.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeleeRecipe {
    pub damage: f32,
    /// Distance at which the attack hits, in world units.
    pub range: f32,
    /// Time between hits.
    #[serde(with = "humantime_serde")]
    pub interval: Duration,
}

impl MeleeRecipe {
    /// The components of this attack.
    fn bundle(&self) -> impl Bundle {
        (
            Melee { range: self.range },
            MeleeCooldown::new(self.interval),
            Stat::<MeleeDamage>::new(self.damage),
        )
    }
}

impl Validate for MeleeRecipe {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.damage.finite(&format!("{field}.damage"))?;
        self.range.positive(&format!("{field}.range"))?;
        self.interval.positive(&format!("{field}.interval"))
    }
}

/// An enemy or defender variant.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentRecipe {
    pub health: f32,
    /// Walking speed, in world units per second.
    pub speed: f32,
    /// Vision radius, in world units. Also the area radius of a guard.
    pub sight: f32,
    pub targets: Targets,
    pub movement: Roaming,
    /// Distance, in world units, at which the agent stops when walking up to its target. `None` is
    /// a stationary agent, which only acts on what comes to it.
    pub pursue: Option<f32>,
    pub melee: Option<MeleeRecipe>,
    pub visual: Visual,
}

impl AgentRecipe {
    /// Spawns the agent at `position`, tagged with its category and id.
    pub(super) fn spawn(
        &self,
        commands: &mut Commands,
        look: Option<&Look>,
        category: impl Bundle,
        category_tag: &str,
        id: &str,
        position: Vec2,
    ) -> Entity {
        let sight = Sight { radius: self.sight };
        let pursue = self.pursue.map(|distance| Pursue { distance });
        let mut agent = commands.spawn((
            Name::new(id.to_owned()),
            category,
            Tags::new([category_tag, id]),
            Health::new(self.health),
            Stat::<MoveSpeed>::new(self.speed),
            self.targets.clone(),
            Transform::from_translation(
                position.on_ground() + Vec3::Y * self.visual.shape.height(),
            ),
            DespawnOnExit(GameState::InLevel),
        ));

        match self.movement {
            Roaming::FollowPath => agent.insert((FollowPath::default(), sight)),
            Roaming::Guard => agent.insert((
                Guard { radius: self.sight },
                Home(position),
                sight,
                SightAnchor(position),
            )),
        };

        if let Some(pursue) = pursue {
            agent.insert(pursue);
        }

        if let Some(melee) = &self.melee {
            agent.insert(melee.bundle());
        }

        if let Some(look) = look {
            agent.insert((
                Mesh3d(look.mesh.clone()),
                MeshMaterial3d(look.material.clone()),
            ));
        }

        agent.id()
    }
}

impl Validate for AgentRecipe {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.health.positive(&format!("{field}.health"))?;
        self.speed.positive(&format!("{field}.speed"))?;
        self.sight.positive(&format!("{field}.sight"))?;

        if let Some(pursue) = self.pursue {
            pursue.non_negative(&format!("{field}.pursue"))?;
        }

        if let Some(melee) = &self.melee {
            melee.validate(&format!("{field}.melee"))?;
        }

        if let (Some(pursue), Some(melee)) = (self.pursue, &self.melee)
            && pursue > melee.range
        {
            return Err(LevelError::TooLarge {
                field: format!("{field}.pursue"),
                max: melee.range,
            });
        }

        self.visual.validate(&format!("{field}.visual"))
    }
}
