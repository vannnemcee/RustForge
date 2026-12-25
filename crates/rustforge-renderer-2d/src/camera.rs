//! Orthographic 2D camera with zoom, rotation, screen-to-world conversion, and pixel-perfect mode.

use rustforge_core::{Mat4, Vec2, Vec3, Vec4};

/// Orthographic 2D camera centered on [`Self::position`] in world space (`+X` right, `+Y` up).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera2D {
    /// Camera center position in world coordinates (pixels at `zoom = 1.0`).
    pub position: Vec2,
    /// Zoom multiplier (`1.0` = 1 world unit per pixel, `2.0` = 2x zoom in).
    pub zoom: f32,
    /// Counter-clockwise camera roll rotation in radians.
    pub rotation_radians: f32,
    /// Viewport dimensions in pixels `(width, height)`.
    pub viewport_size: Vec2,
    /// When `true`, snaps camera translation to whole pixel increments to prevent pixel shimmer.
    pub pixel_perfect: bool,
}

impl Default for Camera2D {
    fn default() -> Self {
        Self::new(1280.0, 720.0)
    }
}

impl Camera2D {
    /// Minimum allowed zoom multiplier to prevent degenerate projections.
    pub const MIN_ZOOM: f32 = 0.05;
    /// Maximum allowed zoom multiplier.
    pub const MAX_ZOOM: f32 = 64.0;

    /// Creates a new orthographic [`Camera2D`] for the given viewport dimensions.
    #[must_use]
    pub fn new(viewport_width: f32, viewport_height: f32) -> Self {
        Self {
            position: Vec2::ZERO,
            zoom: 1.0,
            rotation_radians: 0.0,
            viewport_size: Vec2::new(viewport_width.max(1.0), viewport_height.max(1.0)),
            pixel_perfect: false,
        }
    }

    /// Updates the camera viewport size safely (ignoring zero-dimension minimize events).
    pub fn set_viewport_size(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.viewport_size = Vec2::new(width as f32, height as f32);
        }
    }

    /// Sets camera zoom clamped to `[Self::MIN_ZOOM, Self::MAX_ZOOM]`.
    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
    }

    /// Multiplies current zoom by `factor` (clamped).
    pub fn zoom_by(&mut self, factor: f32) {
        self.set_zoom(self.zoom * factor);
    }

    /// Translates the camera in world space by `delta`.
    pub fn pan(&mut self, delta: Vec2) {
        self.position += delta;
    }

    /// Computes the combined orthographic `projection * view` matrix compatible with `wgpu` NDC (`z in [0, 1]`).
    #[must_use]
    pub fn view_projection_matrix(&self) -> Mat4 {
        let zoom = self.zoom.clamp(Self::MIN_ZOOM, Self::MAX_ZOOM);
        let effective_zoom = if self.pixel_perfect {
            zoom.round().max(1.0)
        } else {
            zoom
        };

        let half_w = (self.viewport_size.x.max(1.0) * 0.5) / effective_zoom;
        let half_h = (self.viewport_size.y.max(1.0) * 0.5) / effective_zoom;

        let projection = Mat4::orthographic_rh(-half_w, half_w, -half_h, half_h, -1000.0, 1000.0);

        let pos = if self.pixel_perfect {
            self.position.round()
        } else {
            self.position
        };

        let view = Mat4::from_rotation_z(-self.rotation_radians)
            * Mat4::from_translation(Vec3::new(-pos.x, -pos.y, 0.0));

        projection * view
    }

    /// Converts a screen pixel coordinate (origin top-left, `+Y` down) into 2D world space.
    #[must_use]
    pub fn screen_to_world(&self, screen_pos: Vec2) -> Vec2 {
        let width = self.viewport_size.x.max(1.0);
        let height = self.viewport_size.y.max(1.0);

        let ndc_x = (screen_pos.x / width) * 2.0 - 1.0;
        let ndc_y = 1.0 - (screen_pos.y / height) * 2.0;

        let inv_vp = self.view_projection_matrix().inverse();
        let world = inv_vp * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
        Vec2::new(world.x, world.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_screen_center_to_camera_position() {
        let mut cam = Camera2D::new(800.0, 600.0);
        cam.position = Vec2::new(42.0, -18.0);
        cam.set_zoom(2.0);

        let center = cam.screen_to_world(Vec2::new(400.0, 300.0));
        assert!((center - cam.position).length() < 1e-3);
    }

    #[test]
    fn pixel_perfect_snaps_camera_translation() {
        let mut cam = Camera2D::new(640.0, 360.0);
        cam.pixel_perfect = true;
        cam.position = Vec2::new(10.3, 20.4);
        let m1 = cam.view_projection_matrix();

        cam.position = Vec2::new(10.0, 20.0);
        let m2 = cam.view_projection_matrix();

        assert_eq!(m1, m2);
    }
}
