//! 3D perspective and orthographic camera with orbit, pan, and zoom controls.

use rustforge_core::{Mat4, Vec3};

/// Projection mode for [`Camera3D`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Projection3D {
    /// Perspective projection suitable for 3D games and 3D scene editing.
    Perspective {
        /// Vertical field of view in radians.
        fov_y_radians: f32,
        /// Near clipping plane distance (`> 0.0`).
        near: f32,
        /// Far clipping plane distance (`> near`).
        far: f32,
    },
    /// Orthographic projection suitable for architectural/isometric 3D views.
    Orthographic {
        /// Half-height of the orthographic view volume in world units.
        half_height: f32,
        /// Near clipping plane distance.
        near: f32,
        /// Far clipping plane distance.
        far: f32,
    },
}

impl Default for Projection3D {
    fn default() -> Self {
        Self::Perspective {
            fov_y_radians: 45.0_f32.to_radians(),
            near: 0.1,
            far: 500.0,
        }
    }
}

/// 3D camera supporting both perspective and orthographic projection as well as
/// orbit-style editor navigation around a focus target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3D {
    /// World-space focus point the camera looks at and orbits around.
    pub target: Vec3,
    /// Orbit distance from `target`.
    pub distance: f32,
    /// Horizontal orbit angle in radians around the world `+Y` axis.
    pub yaw_radians: f32,
    /// Vertical elevation angle in radians (clamped inside `(-pi/2, pi/2)`).
    pub pitch_radians: f32,
    /// Viewport aspect ratio (`width / height`).
    pub aspect_ratio: f32,
    /// Active projection mode (`Perspective` or `Orthographic`).
    pub projection: Projection3D,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self::from_orbit(
            Vec3::new(0.0, 0.7, 0.0),
            7.5,
            35.0_f32.to_radians(),
            26.0_f32.to_radians(),
            16.0 / 9.0,
        )
    }
}

impl Camera3D {
    /// Minimum orbit distance from target.
    pub const MIN_DISTANCE: f32 = 1.0;
    /// Maximum orbit distance from target.
    pub const MAX_DISTANCE: f32 = 200.0;
    /// Maximum pitch elevation in radians (~85 degrees) to prevent gimbal flip.
    pub const MAX_PITCH_RADIANS: f32 = 1.48;

    /// Constructs a [`Camera3D`] orbiting `target` at spherical coordinates `(distance, yaw, pitch)`.
    #[must_use]
    pub fn from_orbit(
        target: Vec3,
        distance: f32,
        yaw_radians: f32,
        pitch_radians: f32,
        aspect_ratio: f32,
    ) -> Self {
        Self {
            target,
            distance: distance.clamp(Self::MIN_DISTANCE, Self::MAX_DISTANCE),
            yaw_radians,
            pitch_radians: pitch_radians.clamp(-Self::MAX_PITCH_RADIANS, Self::MAX_PITCH_RADIANS),
            aspect_ratio: aspect_ratio.max(0.01),
            projection: Projection3D::default(),
        }
    }

    /// Updates aspect ratio from physical viewport dimensions (ignoring `0x0` minimize events).
    pub fn set_viewport_size(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.aspect_ratio = (width as f32) / (height as f32);
        }
    }

    /// Computes the camera's world-space eye position from its orbit parameters.
    #[must_use]
    pub fn position(&self) -> Vec3 {
        let cos_pitch = self.pitch_radians.cos();
        let offset = Vec3::new(
            self.distance * cos_pitch * self.yaw_radians.sin(),
            self.distance * self.pitch_radians.sin(),
            self.distance * cos_pitch * self.yaw_radians.cos(),
        );
        self.target + offset
    }

    /// Orbits the camera around [`Self::target`] by `(delta_yaw, delta_pitch)` radians.
    pub fn orbit(&mut self, delta_yaw: f32, delta_pitch: f32) {
        self.yaw_radians += delta_yaw;
        self.pitch_radians =
            (self.pitch_radians + delta_pitch).clamp(-Self::MAX_PITCH_RADIANS, Self::MAX_PITCH_RADIANS);
    }

    /// Scales orbit distance by `factor` (and adjusts orthographic half-height proportionally).
    pub fn zoom(&mut self, factor: f32) {
        let clamped_factor = factor.clamp(0.1, 10.0);
        self.distance =
            (self.distance * clamped_factor).clamp(Self::MIN_DISTANCE, Self::MAX_DISTANCE);
        if let Projection3D::Orthographic { half_height, .. } = &mut self.projection {
            *half_height = (*half_height * clamped_factor).clamp(0.5, 100.0);
        }
    }

    /// Pans [`Self::target`] parallel to the ground (`XZ`) plane relative to camera yaw.
    pub fn pan_ground(&mut self, right_amount: f32, forward_amount: f32) {
        let forward_xz = Vec3::new(-self.yaw_radians.sin(), 0.0, -self.yaw_radians.cos());
        let right_xz = Vec3::new(self.yaw_radians.cos(), 0.0, -self.yaw_radians.sin());
        self.target += right_xz * right_amount + forward_xz * forward_amount;
    }

    /// Toggles between [`Projection3D::Perspective`] and [`Projection3D::Orthographic`].
    pub fn toggle_projection(&mut self) {
        self.projection = match self.projection {
            Projection3D::Perspective { near, far, .. } => Projection3D::Orthographic {
                half_height: (self.distance * 0.45).clamp(1.0, 50.0),
                near,
                far,
            },
            Projection3D::Orthographic { near, far, .. } => Projection3D::Perspective {
                fov_y_radians: 45.0_f32.to_radians(),
                near: near.max(0.05),
                far,
            },
        };
    }

    /// Returns `true` if the active projection is orthographic.
    #[must_use]
    pub const fn is_orthographic(&self) -> bool {
        matches!(self.projection, Projection3D::Orthographic { .. })
    }

    /// Computes the right-handed view matrix looking from [`Self::position`] toward [`Self::target`].
    #[must_use]
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.position(), self.target, Vec3::Y)
    }

    /// Computes the projection matrix compatible with `wgpu` clip space (`z in [0, 1]`).
    #[must_use]
    pub fn projection_matrix(&self) -> Mat4 {
        match self.projection {
            Projection3D::Perspective {
                fov_y_radians,
                near,
                far,
            } => Mat4::perspective_rh(fov_y_radians, self.aspect_ratio.max(0.01), near, far),
            Projection3D::Orthographic {
                half_height,
                near,
                far,
            } => {
                let half_w = half_height * self.aspect_ratio.max(0.01);
                Mat4::orthographic_rh(-half_w, half_w, -half_height, half_height, near, far)
            }
        }
    }

    /// Computes the combined `projection * view` matrix.
    #[must_use]
    pub fn view_projection_matrix(&self) -> Mat4 {
        self.projection_matrix() * self.view_matrix()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_position_respects_distance_and_pitch_clamp() {
        let mut cam = Camera3D::from_orbit(Vec3::ZERO, 10.0, 0.0, 0.0, 16.0 / 9.0);
        assert!((cam.position() - Vec3::new(0.0, 0.0, 10.0)).length() < 1e-4);

        cam.orbit(0.0, 5.0);
        assert!(cam.pitch_radians <= Camera3D::MAX_PITCH_RADIANS);
        assert!((cam.position().length() - 10.0).abs() < 1e-4);
    }

    #[test]
    fn toggles_between_perspective_and_orthographic() {
        let mut cam = Camera3D::default();
        assert!(!cam.is_orthographic());
        cam.toggle_projection();
        assert!(cam.is_orthographic());
        assert!(cam.view_projection_matrix().is_finite());
        cam.toggle_projection();
        assert!(!cam.is_orthographic());
    }
}
