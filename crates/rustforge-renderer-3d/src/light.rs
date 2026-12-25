//! 3D scene lighting definitions (ambient, directional, point, and spot lights).

use rustforge_core::{Color, Vec3};

/// Infinite-distance directional light (e.g., sun or studio key light).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirectionalLight {
    /// World-space travel direction of the light rays (normalized during upload).
    pub direction: Vec3,
    /// Linear RGB light color.
    pub color: Color,
    /// Luminous intensity multiplier.
    pub intensity: f32,
}

impl Default for DirectionalLight {
    fn default() -> Self {
        Self {
            direction: Vec3::new(-0.55, -0.85, -0.45).normalize(),
            color: Color::rgb(1.0, 0.96, 0.90),
            intensity: 1.35,
        }
    }
}

/// Omnidirectional local point light with distance attenuation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointLight {
    /// World-space light position.
    pub position: Vec3,
    /// Linear RGB light color.
    pub color: Color,
    /// Luminous intensity multiplier.
    pub intensity: f32,
    /// Maximum attenuation range in world units.
    pub range: f32,
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            position: Vec3::new(3.0, 2.5, 2.5),
            color: Color::rgb(0.35, 0.78, 1.0),
            intensity: 2.2,
            range: 14.0,
        }
    }
}

/// Cone-shaped directional spot light (struct foundation ready for multi-light shader expansion in M8).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpotLight {
    /// World-space light position.
    pub position: Vec3,
    /// Normalized cone aim direction.
    pub direction: Vec3,
    /// Linear RGB light color.
    pub color: Color,
    /// Luminous intensity multiplier.
    pub intensity: f32,
    /// Inner cone half-angle in radians.
    pub inner_angle_radians: f32,
    /// Outer cone half-angle in radians.
    pub outer_angle_radians: f32,
    /// Maximum attenuation range in world units.
    pub range: f32,
}

impl Default for SpotLight {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 5.0, 0.0),
            direction: Vec3::NEG_Y,
            color: Color::WHITE,
            intensity: 2.0,
            inner_angle_radians: 18.0_f32.to_radians(),
            outer_angle_radians: 30.0_f32.to_radians(),
            range: 16.0,
        }
    }
}

/// Active lighting state uploaded to the 3D shader each frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneLighting {
    /// Sky/ambient hemisphere color.
    pub ambient_color: Color,
    /// Ambient light strength multiplier.
    pub ambient_intensity: f32,
    /// Primary directional key light.
    pub directional: DirectionalLight,
    /// Primary local point accent light.
    pub point: PointLight,
    /// Primary directional spot light with smooth inner/outer cone falloff.
    pub spot: SpotLight,
}

impl Default for SceneLighting {
    fn default() -> Self {
        Self {
            ambient_color: Color::rgb(0.65, 0.76, 0.94),
            ambient_intensity: 0.42,
            directional: DirectionalLight::default(),
            point: PointLight::default(),
            spot: SpotLight {
                position: Vec3::new(-3.2, 4.5, 3.0),
                direction: Vec3::new(0.55, -0.75, -0.45).normalize(),
                color: Color::rgb(1.0, 0.84, 0.58),
                intensity: 2.6,
                inner_angle_radians: 14.0_f32.to_radians(),
                outer_angle_radians: 26.0_f32.to_radians(),
                range: 18.0,
            },
        }
    }
}
