//! Shared geometric, color, and transform primitives used by both 2D and 3D systems.

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// 3D spatial transform (translation, rotation, scale) shared by 2D and 3D entities.
///
/// In 2D workflows, `translation.z` represents depth/Z-order and rotations occur
/// around the Z axis (`Transform::from_xy_rotation`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    /// World or local position in 3D space.
    pub translation: Vec3,
    /// Orientation stored as a unit quaternion.
    pub rotation: Quat,
    /// Non-uniform scale along X, Y, and Z axes.
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform {
    /// Identity transform at the origin with no rotation and unit scale.
    pub const IDENTITY: Self = Self {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    /// Creates a transform positioned at `(x, y, z)` with identity rotation and unit scale.
    #[must_use]
    pub const fn from_xyz(x: f32, y: f32, z: f32) -> Self {
        Self {
            translation: Vec3::new(x, y, z),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    /// Creates a 2D transform positioned at `(x, y, 0.0)` with identity rotation and unit scale.
    #[must_use]
    pub const fn from_xy(x: f32, y: f32) -> Self {
        Self::from_xyz(x, y, 0.0)
    }

    /// Creates a 2D transform positioned at `(x, y, z)` rotated around the Z axis in radians.
    #[must_use]
    pub fn from_xy_rotation(x: f32, y: f32, z: f32, angle_radians: f32) -> Self {
        Self {
            translation: Vec3::new(x, y, z),
            rotation: Quat::from_rotation_z(angle_radians),
            scale: Vec3::ONE,
        }
    }

    /// Creates a transform with the given `translation`.
    #[must_use]
    pub const fn from_translation(translation: Vec3) -> Self {
        Self {
            translation,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    /// Creates a transform with the given `rotation`.
    #[must_use]
    pub const fn from_rotation(rotation: Quat) -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation,
            scale: Vec3::ONE,
        }
    }

    /// Creates a transform with the given `scale`.
    #[must_use]
    pub const fn from_scale(scale: Vec3) -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale,
        }
    }

    /// Returns a copy of this transform with updated `translation`.
    #[must_use]
    pub const fn with_translation(mut self, translation: Vec3) -> Self {
        self.translation = translation;
        self
    }

    /// Returns a copy of this transform with updated `rotation`.
    #[must_use]
    pub const fn with_rotation(mut self, rotation: Quat) -> Self {
        self.rotation = rotation;
        self
    }

    /// Returns a copy of this transform with updated `scale`.
    #[must_use]
    pub const fn with_scale(mut self, scale: Vec3) -> Self {
        self.scale = scale;
        self
    }

    /// Computes the affine 4x4 transformation matrix (`T * R * S`).
    #[must_use]
    pub fn to_mat4(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }

    /// Combines this parent transform with a `child` local transform.
    #[must_use]
    pub fn mul_transform(&self, child: &Self) -> Self {
        let translation = self.translation + self.rotation * (self.scale * child.translation);
        let rotation = (self.rotation * child.rotation).normalize();
        let scale = self.scale * child.scale;
        Self {
            translation,
            rotation,
            scale,
        }
    }

    /// Returns the local forward direction vector (`-Z` right-handed convention).
    #[must_use]
    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    /// Returns the local right direction vector (`+X`).
    #[must_use]
    pub fn right(&self) -> Vec3 {
        self.rotation * Vec3::X
    }

    /// Returns the local up direction vector (`+Y`).
    #[must_use]
    pub fn up(&self) -> Vec3 {
        self.rotation * Vec3::Y
    }

    /// Returns rotation angles in degrees as `(pitch_x, yaw_y, roll_z)` using `YXZ` order.
    #[must_use]
    pub fn euler_degrees(&self) -> Vec3 {
        let (y, x, z) = self.rotation.to_euler(EulerRot::YXZ);
        Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
    }

    /// Sets [`Self::rotation`] from Euler angles in degrees `(pitch_x, yaw_y, roll_z)` using `YXZ` order.
    pub fn set_euler_degrees(&mut self, degrees: Vec3) {
        self.rotation = Quat::from_euler(
            EulerRot::YXZ,
            degrees.y.to_radians(),
            degrees.x.to_radians(),
            degrees.z.to_radians(),
        );
    }
}

/// Linear RGBA color (`0.0..=1.0`) for sprites, materials, lights, and tinting.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Color {
    /// Red channel.
    pub r: f32,
    /// Green channel.
    pub g: f32,
    /// Blue channel.
    pub b: f32,
    /// Alpha channel.
    pub a: f32,
}

impl Color {
    /// Opaque white `(1, 1, 1, 1)`.
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);
    /// Opaque black `(0, 0, 0, 1)`.
    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);
    /// Fully transparent black `(0, 0, 0, 0)`.
    pub const TRANSPARENT: Self = Self::rgba(0.0, 0.0, 0.0, 0.0);
    /// Opaque red `(1, 0, 0, 1)`.
    pub const RED: Self = Self::rgba(1.0, 0.0, 0.0, 1.0);
    /// Opaque green `(0, 1, 0, 1)`.
    pub const GREEN: Self = Self::rgba(0.0, 1.0, 0.0, 1.0);
    /// Opaque blue `(0, 0, 1, 1)`.
    pub const BLUE: Self = Self::rgba(0.0, 0.0, 1.0, 1.0);

    /// Creates a color from RGBA `f32` channels.
    #[must_use]
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// Creates an opaque color from RGB `f32` channels (`a = 1.0`).
    #[must_use]
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::rgba(r, g, b, 1.0)
    }

    /// Creates a color from 8-bit `0..=255` RGBA bytes.
    #[must_use]
    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self::rgba(
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
            f32::from(a) / 255.0,
        )
    }

    /// Returns `[r, g, b, a]` suitable for GPU uniform and vertex buffers.
    #[must_use]
    pub const fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::WHITE
    }
}

/// 2D axis-aligned rectangle used for sprite UV regions, tile bounds, and 2D culling.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    /// Minimum X coordinate.
    pub x: f32,
    /// Minimum Y coordinate.
    pub y: f32,
    /// Rectangle width.
    pub width: f32,
    /// Rectangle height.
    pub height: f32,
}

impl Rect {
    /// Unit UV rectangle covering `(0, 0)` to `(1, 1)`.
    pub const UNIT: Self = Self::new(0.0, 0.0, 1.0, 1.0);

    /// Creates a new rectangle.
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Returns the minimum `(x, y)` corner.
    #[must_use]
    pub const fn min(self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }

    /// Returns the maximum `(x + width, y + height)` corner.
    #[must_use]
    pub fn max(self) -> Vec2 {
        Vec2::new(self.x + self.width, self.y + self.height)
    }

    /// Returns the center point of the rectangle.
    #[must_use]
    pub fn center(self) -> Vec2 {
        Vec2::new(self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    /// Returns `true` if `point` lies inside or on the boundary of this rectangle.
    #[must_use]
    pub fn contains(self, point: Vec2) -> bool {
        point.x >= self.x
            && point.x <= self.x + self.width
            && point.y >= self.y
            && point.y <= self.y + self.height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transform_identity_and_matrix() {
        let t = Transform::IDENTITY;
        assert_eq!(t.to_mat4(), Mat4::IDENTITY);
        assert_eq!(t.forward(), Vec3::NEG_Z);
        assert_eq!(t.right(), Vec3::X);
        assert_eq!(t.up(), Vec3::Y);
    }

    #[test]
    fn transform_parent_child_composition() {
        let parent = Transform::from_xyz(10.0, 0.0, 0.0).with_scale(Vec3::splat(2.0));
        let child = Transform::from_xyz(3.0, 4.0, 0.0);
        let world = parent.mul_transform(&child);

        assert!((world.translation - Vec3::new(16.0, 8.0, 0.0)).length() < 1e-5);
        assert_eq!(world.scale, Vec3::splat(2.0));
    }

    #[test]
    fn transform_euler_round_trip() {
        let mut t = Transform::IDENTITY;
        t.set_euler_degrees(Vec3::new(15.0, 45.0, 30.0));
        let back = t.euler_degrees();
        assert!((back.x - 15.0).abs() < 1e-3);
        assert!((back.y - 45.0).abs() < 1e-3);
        assert!((back.z - 30.0).abs() < 1e-3);
    }

    #[test]
    fn color_from_rgba8_and_array() {
        let c = Color::from_rgba8(255, 0, 128, 255);
        let arr = c.to_array();
        assert_eq!(arr[0], 1.0);
        assert_eq!(arr[1], 0.0);
        assert!((arr[2] - (128.0 / 255.0)).abs() < 1e-6);
        assert_eq!(arr[3], 1.0);
    }

    #[test]
    fn rect_contains_and_center() {
        let rect = Rect::new(10.0, 20.0, 100.0, 50.0);
        assert_eq!(rect.center(), Vec2::new(60.0, 45.0));
        assert!(rect.contains(Vec2::new(10.0, 20.0)));
        assert!(rect.contains(Vec2::new(60.0, 45.0)));
        assert!(!rect.contains(Vec2::new(9.9, 20.0)));
    }
}
