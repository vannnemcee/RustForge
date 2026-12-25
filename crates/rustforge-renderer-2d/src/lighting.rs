//! 2D ambient and radial point lighting definitions for [`crate::Renderer2D`].

use rustforge_core::{Color, Vec2};
use serde::{Deserialize, Serialize};

/// Maximum simultaneous 2D point lights evaluated per frame in `sprite_2d.wgsl`.
pub const MAX_LIGHTS_2D: usize = 8;

/// Radial 2D point light casting smooth circular illumination over sprites and tilemaps.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PointLight2D {
    /// World-space 2D center of the light.
    pub position: Vec2,
    /// Linear RGB light color.
    pub color: Color,
    /// Brightness multiplier.
    pub intensity: f32,
    /// Effective illumination radius in 2D world units (pixels at `zoom = 1.0`).
    pub radius: f32,
}

impl PointLight2D {
    /// Creates a new [`PointLight2D`].
    #[must_use]
    pub fn new(position: Vec2, color: Color, intensity: f32, radius: f32) -> Self {
        Self {
            position,
            color,
            intensity: intensity.max(0.0),
            radius: radius.max(1.0),
        }
    }
}

/// Complete 2D lighting state uploaded to `@group(0) @binding(1)` in `sprite_2d.wgsl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lighting2D {
    /// Base ambient light color.
    pub ambient_color: Color,
    /// Base ambient light intensity (`1.0` = full unlit brightness).
    pub ambient_intensity: f32,
    /// Active point lights (up to [`MAX_LIGHTS_2D`] evaluated by the shader).
    pub lights: Vec<PointLight2D>,
}

impl Default for Lighting2D {
    fn default() -> Self {
        Self::unlit()
    }
}

impl Lighting2D {
    /// Full-brightness ambient lighting with no dynamic point lights.
    #[must_use]
    pub fn unlit() -> Self {
        Self {
            ambient_color: Color::WHITE,
            ambient_intensity: 1.0,
            lights: Vec::new(),
        }
    }

    /// Dim ambient preset suited for showcasing colored [`PointLight2D`] sources.
    #[must_use]
    pub fn moody(ambient_intensity: f32) -> Self {
        Self {
            ambient_color: Color::rgb(0.68, 0.74, 0.90),
            ambient_intensity: ambient_intensity.clamp(0.0, 2.0),
            lights: Vec::new(),
        }
    }
}
