//! Load-time validation of level values.
//!
//! Every section of a level validates its own fields with [`Validate`], next to its type, using the
//! [`LevelValue`] checks; a bad value fails the load with a [`LevelError`] naming its field.

use std::collections::BTreeMap;
use std::time::Duration;

use bevy::prelude::*;
use thiserror::Error;

/// Why a level definition is invalid. Each variant names the offending field.
#[derive(Error, Debug, Clone, PartialEq)]
pub enum LevelError {
    #[error("{field} must lie within the field")]
    OutsideField { field: String },
    #[error("{field} overlaps another bed")]
    OverlappingBeds { field: String },
    #[error("map.beds[0] must have a first cell where seed.crop can be planted")]
    NoOpeningSite,
    #[error("{field} must be a finite number")]
    NotFinite { field: String },
    #[error("{field} must be greater than zero")]
    NotPositive { field: String },
    #[error("{field} must not be negative")]
    Negative { field: String },
    #[error("{field} must be at most {max}")]
    TooLarge { field: String, max: f32 },
    #[error("{field} is {key:?}; a key must be a letter from A to Z")]
    NotALetterKey { field: String, key: char },
    #[error("{field} is {key:?}, which is already used by {used_by}")]
    KeyTaken {
        field: String,
        key: char,
        used_by: String,
    },
    #[error("{field} names {id:?}, which is not in {section}")]
    UnknownRecipe {
        field: String,
        id: String,
        section: &'static str,
    },
    #[error("trade.sells must offer at least one defender")]
    NothingForSale,
}

impl LevelError {
    /// Fails unless `recipes` has `id`.
    pub fn require_recipe<T>(
        recipes: &BTreeMap<String, T>,
        field: String,
        id: &str,
        section: &'static str,
    ) -> Result<(), Self> {
        if recipes.contains_key(id) {
            return Ok(());
        }

        Err(Self::UnknownRecipe {
            field,
            id: id.to_owned(),
            section,
        })
    }
}

/// A level value that load-time validation checks.
pub trait LevelValue {
    /// Fails unless the value is finite.
    fn finite(&self, field: &str) -> Result<(), LevelError>;

    /// Fails unless the value is finite and greater than zero.
    fn positive(&self, field: &str) -> Result<(), LevelError>;

    /// Fails unless the value is finite and zero or more.
    fn non_negative(&self, field: &str) -> Result<(), LevelError>;
}

/// A section of the level that validates its own fields, named under `field`.
pub trait Validate {
    fn validate(&self, field: &str) -> Result<(), LevelError>;
}

impl LevelValue for f32 {
    fn finite(&self, field: &str) -> Result<(), LevelError> {
        if self.is_finite() {
            return Ok(());
        }

        Err(LevelError::NotFinite {
            field: field.to_owned(),
        })
    }

    fn positive(&self, field: &str) -> Result<(), LevelError> {
        self.finite(field)?;

        if *self > 0.0 {
            return Ok(());
        }

        Err(LevelError::NotPositive {
            field: field.to_owned(),
        })
    }

    fn non_negative(&self, field: &str) -> Result<(), LevelError> {
        self.finite(field)?;

        if *self >= 0.0 {
            return Ok(());
        }

        Err(LevelError::Negative {
            field: field.to_owned(),
        })
    }
}

impl LevelValue for Duration {
    fn finite(&self, _field: &str) -> Result<(), LevelError> {
        Ok(())
    }

    fn positive(&self, field: &str) -> Result<(), LevelError> {
        if !self.is_zero() {
            return Ok(());
        }

        Err(LevelError::NotPositive {
            field: field.to_owned(),
        })
    }

    fn non_negative(&self, _field: &str) -> Result<(), LevelError> {
        Ok(())
    }
}

impl LevelValue for Vec2 {
    fn finite(&self, field: &str) -> Result<(), LevelError> {
        self.x.finite(field)?;
        self.y.finite(field)
    }

    fn positive(&self, field: &str) -> Result<(), LevelError> {
        self.x.positive(field)?;
        self.y.positive(field)
    }

    fn non_negative(&self, field: &str) -> Result<(), LevelError> {
        self.x.non_negative(field)?;
        self.y.non_negative(field)
    }
}
