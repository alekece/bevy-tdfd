//! How content looks: colours and simple low-poly shapes authored in recipes.

use bevy::prelude::*;
use serde::Deserialize;

use crate::level::validate::{LevelError, LevelValue, Validate};

/// An sRGB colour with components from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Rgb(pub f32, pub f32, pub f32);

/// A simple low-poly shape. Sizes are in world units.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub enum Shape {
    Sphere { radius: f32 },
    Capsule { radius: f32, length: f32 },
}

impl Shape {
    /// Height of the shape's center when it rests on the ground.
    pub fn height(&self) -> f32 {
        match *self {
            Shape::Sphere { radius } => radius,
            Shape::Capsule { radius, length } => radius + length / 2.0,
        }
    }

    /// The mesh of the shape.
    pub fn mesh(&self) -> Mesh {
        match *self {
            Shape::Sphere { radius } => Sphere::new(radius)
                .mesh()
                .ico(1)
                .expect("one subdivision is valid"),
            Shape::Capsule { radius, length } => Capsule3d::new(radius, length).into(),
        }
    }
}

/// How an agent looks.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Visual {
    pub shape: Shape,
    pub color: Rgb,
}

/// How a crop looks while growing and once ripe.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CropVisual {
    pub shape: Shape,
    pub color: Rgb,
    pub ripe_color: Rgb,
}

impl From<Rgb> for Color {
    fn from(Rgb(red, green, blue): Rgb) -> Self {
        Color::srgb(red, green, blue)
    }
}

impl LevelValue for Rgb {
    fn finite(&self, field: &str) -> Result<(), LevelError> {
        self.0.finite(field)?;
        self.1.finite(field)?;
        self.2.finite(field)
    }

    fn positive(&self, field: &str) -> Result<(), LevelError> {
        self.0.positive(field)?;
        self.1.positive(field)?;
        self.2.positive(field)
    }

    fn non_negative(&self, field: &str) -> Result<(), LevelError> {
        self.0.non_negative(field)?;
        self.1.non_negative(field)?;
        self.2.non_negative(field)
    }
}

impl Validate for Shape {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        match *self {
            Shape::Sphere { radius } => radius.positive(&format!("{field}.radius")),
            Shape::Capsule { radius, length } => {
                radius.positive(&format!("{field}.radius"))?;
                length.positive(&format!("{field}.length"))
            }
        }
    }
}

impl Validate for Visual {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.shape.validate(&format!("{field}.shape"))?;
        self.color.finite(&format!("{field}.color"))
    }
}

impl Validate for CropVisual {
    fn validate(&self, field: &str) -> Result<(), LevelError> {
        self.shape.validate(&format!("{field}.shape"))?;
        self.color.finite(&format!("{field}.color"))?;
        self.ripe_color.finite(&format!("{field}.ripe_color"))
    }
}
