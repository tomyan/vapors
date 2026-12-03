//! Lights: what a light node is, the scene's ambient level, and the
//! limit one lights uniform sets (`docs/plans/lighting.md`, LT2).

use crate::error::finite_scalar;
use crate::{Colour, SceneError};

/// The most lights in one scene: the size of the lights uniform.
pub const MAX_LIGHTS: usize = 8;

/// What a light node shines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Light {
    /// Parallel rays along the node's -Z, from infinitely far.
    Directional {
        /// Its colour.
        colour: Colour,
        /// A multiplier on the colour, 0 or more.
        intensity: f32,
    },
    /// From the node's position, falling off smoothly to zero at `range`.
    Point {
        /// Its colour.
        colour: Colour,
        /// A multiplier on the colour, 0 or more.
        intensity: f32,
        /// The distance at which it reaches zero, above 0.
        range: f32,
    },
}

impl Light {
    /// Refuses an intensity that is negative or not finite, or a range
    /// that is not above 0.
    ///
    /// # Errors
    ///
    /// [`SceneError::NonFinite`] or [`SceneError::OutOfRange`].
    // Inline: scene3d calls it from another crate since the split, and
    // the release profile has no LTO. It runs once per light added; it is
    // marked with the other two for code size, measured for the three
    // together, not for speed.
    #[inline]
    pub fn check(&self) -> Result<(), SceneError> {
        match *self {
            Self::Directional { intensity, .. } => {
                check_intensity("Light::Directional intensity", intensity)
            }
            Self::Point {
                intensity, range, ..
            } => {
                check_intensity("Light::Point intensity", intensity)?;
                finite_scalar("Light::Point range", range)?;
                if range > 0.0 {
                    return Ok(());
                }
                Err(SceneError::OutOfRange {
                    field: "Light::Point range",
                    value: range,
                    rule: "a distance greater than 0",
                })
            }
        }
    }
}

fn check_intensity(field: &'static str, intensity: f32) -> Result<(), SceneError> {
    finite_scalar(field, intensity)?;
    if intensity >= 0.0 {
        return Ok(());
    }
    Err(SceneError::OutOfRange {
        field,
        value: intensity,
        rule: "an intensity of 0 or more; 0 turns the light off",
    })
}

/// The light every surface gets from every direction: the scene root's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ambient {
    colour: Colour,
    intensity: f32,
}

impl Ambient {
    /// No ambient light: what a scene starts with.
    pub const NONE: Self = Self {
        colour: Colour::BLACK,
        intensity: 0.0,
    };

    /// `colour` times `intensity`.
    ///
    /// # Errors
    ///
    /// [`SceneError::NonFinite`] or [`SceneError::OutOfRange`] for the
    /// intensity.
    pub fn new(colour: Colour, intensity: f32) -> Result<Self, SceneError> {
        check_intensity("Ambient intensity", intensity)?;
        Ok(Self { colour, intensity })
    }

    /// Its colour as linear light, times its intensity.
    #[must_use]
    pub fn linear(&self) -> [f32; 3] {
        self.colour.linear().map(|c| c * self.intensity)
    }
}
