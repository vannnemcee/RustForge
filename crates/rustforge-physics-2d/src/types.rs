//! 2D physics component descriptors, collision events, and raycast hit types.

use rustforge_core::Vec2;
use rustforge_scene::Entity;
use serde::{Deserialize, Serialize};

/// Motion integration mode for a 2D rigid body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RigidBodyType2D {
    /// Immovable solid geometry (floors, walls, tilemaps).
    Static,
    /// Fully simulated body affected by gravity, impulses, and collisions.
    #[default]
    Dynamic,
    /// User/script-driven body that pushes dynamic bodies without being pushed back.
    Kinematic,
}

/// Collision shape geometry for a 2D collider.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ColliderShape2D {
    /// Axis-aligned box defined by half-width and half-height.
    Box {
        /// Half-extents `(half_width, half_height)` in world units.
        half_extents: Vec2,
    },
    /// Circle defined by radius in world units.
    Circle {
        /// Circle radius in world units.
        radius: f32,
    },
}

/// Serializable 2D rigid body descriptor component.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RigidBody2D {
    /// Static, Dynamic, or Kinematic body behavior.
    pub body_type: RigidBodyType2D,
    /// Per-body gravity multiplier (`1.0` = normal world gravity, `0.0` = floating).
    pub gravity_scale: f32,
    /// Linear velocity damping factor.
    pub linear_damping: f32,
    /// Prevents angular rotation when `true` (common for 2D platformer characters).
    pub lock_rotation: bool,
    /// Initial linear velocity in world units per second.
    pub initial_velocity: Vec2,
}

impl Default for RigidBody2D {
    fn default() -> Self {
        Self {
            body_type: RigidBodyType2D::Dynamic,
            gravity_scale: 1.0,
            linear_damping: 0.0,
            lock_rotation: false,
            initial_velocity: Vec2::ZERO,
        }
    }
}

impl RigidBody2D {
    /// Creates a static rigid body descriptor.
    #[must_use]
    pub const fn static_body() -> Self {
        Self {
            body_type: RigidBodyType2D::Static,
            gravity_scale: 0.0,
            linear_damping: 0.0,
            lock_rotation: true,
            initial_velocity: Vec2::ZERO,
        }
    }

    /// Creates a dynamic rigid body descriptor.
    #[must_use]
    pub const fn dynamic() -> Self {
        Self {
            body_type: RigidBodyType2D::Dynamic,
            gravity_scale: 1.0,
            linear_damping: 0.05,
            lock_rotation: false,
            initial_velocity: Vec2::ZERO,
        }
    }

    /// Creates a kinematic rigid body descriptor.
    #[must_use]
    pub const fn kinematic() -> Self {
        Self {
            body_type: RigidBodyType2D::Kinematic,
            gravity_scale: 0.0,
            linear_damping: 0.0,
            lock_rotation: true,
            initial_velocity: Vec2::ZERO,
        }
    }
}

/// Serializable 2D collider descriptor component.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Collider2D {
    /// Box or Circle shape.
    pub shape: ColliderShape2D,
    /// Bounciness (`0.0` = no bounce, `1.0` = perfectly elastic).
    pub restitution: f32,
    /// Surface friction coefficient.
    pub friction: f32,
    /// Trigger-only sensor (emits collision events without solid physical response).
    pub is_sensor: bool,
}

impl Collider2D {
    /// Creates a solid box collider with `half_extents`.
    #[must_use]
    pub const fn cuboid(half_extents: Vec2) -> Self {
        Self {
            shape: ColliderShape2D::Box { half_extents },
            restitution: 0.2,
            friction: 0.5,
            is_sensor: false,
        }
    }

    /// Creates a solid circle collider with `radius`.
    #[must_use]
    pub const fn circle(radius: f32) -> Self {
        Self {
            shape: ColliderShape2D::Circle { radius },
            restitution: 0.45,
            friction: 0.35,
            is_sensor: false,
        }
    }

    /// Sets restitution (`bounciness`).
    #[must_use]
    pub const fn with_restitution(mut self, restitution: f32) -> Self {
        self.restitution = restitution;
        self
    }

    /// Sets friction coefficient.
    #[must_use]
    pub const fn with_friction(mut self, friction: f32) -> Self {
        self.friction = friction;
        self
    }
}

/// Collision event emitted during [`crate::PhysicsWorld2D::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionEvent2D {
    /// Two entity colliders began touching or overlapping.
    Started {
        /// First entity involved.
        entity_a: Entity,
        /// Second entity involved.
        entity_b: Entity,
    },
    /// Two entity colliders separated.
    Stopped {
        /// First entity involved.
        entity_a: Entity,
        /// Second entity involved.
        entity_b: Entity,
    },
}

/// Result of a 2D raycast query against [`crate::PhysicsWorld2D`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaycastHit2D {
    /// Entity hit by the ray.
    pub entity: Entity,
    /// World-space intersection point.
    pub point: Vec2,
    /// Outward surface normal at the hit point.
    pub normal: Vec2,
    /// Distance from ray origin to the hit point in world units.
    pub distance: f32,
}
