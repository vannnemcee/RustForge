//! 3D physics component descriptors, collision events, and 3D raycast hit types.

use rustforge_core::Vec3;
use rustforge_scene::Entity;
use serde::{Deserialize, Serialize};

/// Motion integration mode for a 3D rigid body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RigidBodyType3D {
    /// Immovable world geometry (floors, walls, terrain).
    Static,
    /// Fully simulated body affected by gravity, impulses, and collisions.
    #[default]
    Dynamic,
    /// Script/controller-driven body pushing dynamic bodies without being pushed back.
    Kinematic,
}

/// Collision shape geometry for a 3D collider.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ColliderShape3D {
    /// Oriented box defined by half-extents `(hx, hy, hz)`.
    Box {
        /// Half-extents along X, Y, and Z axes.
        half_extents: Vec3,
    },
    /// Sphere defined by radius.
    Sphere {
        /// Sphere radius in world units.
        radius: f32,
    },
    /// Vertical Y-aligned capsule defined by cylinder `half_height` and hemisphere `radius`.
    Capsule {
        /// Half-height of the inner cylindrical segment.
        half_height: f32,
        /// Radius of the capsule hemispheres and cylinder.
        radius: f32,
    },
}

/// Serializable 3D rigid body descriptor component.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RigidBody3D {
    /// Static, Dynamic, or Kinematic body mode.
    pub body_type: RigidBodyType3D,
    /// Per-body gravity multiplier.
    pub gravity_scale: f32,
    /// Linear velocity damping factor.
    pub linear_damping: f32,
    /// Locks all rotational degrees of freedom when `true`.
    pub lock_rotations: bool,
    /// Initial linear velocity in world units per second.
    pub initial_velocity: Vec3,
}

impl Default for RigidBody3D {
    fn default() -> Self {
        Self::dynamic()
    }
}

impl RigidBody3D {
    /// Creates a static 3D rigid body descriptor.
    #[must_use]
    pub const fn static_body() -> Self {
        Self {
            body_type: RigidBodyType3D::Static,
            gravity_scale: 0.0,
            linear_damping: 0.0,
            lock_rotations: true,
            initial_velocity: Vec3::ZERO,
        }
    }

    /// Creates a dynamic 3D rigid body descriptor.
    #[must_use]
    pub const fn dynamic() -> Self {
        Self {
            body_type: RigidBodyType3D::Dynamic,
            gravity_scale: 1.0,
            linear_damping: 0.08,
            lock_rotations: false,
            initial_velocity: Vec3::ZERO,
        }
    }

    /// Creates a kinematic 3D rigid body descriptor.
    #[must_use]
    pub const fn kinematic() -> Self {
        Self {
            body_type: RigidBodyType3D::Kinematic,
            gravity_scale: 0.0,
            linear_damping: 0.0,
            lock_rotations: true,
            initial_velocity: Vec3::ZERO,
        }
    }
}

/// Serializable 3D collider descriptor component.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Collider3D {
    /// Box, Sphere, or Capsule shape.
    pub shape: ColliderShape3D,
    /// Restitution (`0.0..=1.0`, bounciness).
    pub restitution: f32,
    /// Surface friction coefficient.
    pub friction: f32,
    /// Trigger-only sensor flag.
    pub is_sensor: bool,
}

impl Collider3D {
    /// Creates a solid box collider.
    #[must_use]
    pub const fn cuboid(half_extents: Vec3) -> Self {
        Self {
            shape: ColliderShape3D::Box { half_extents },
            restitution: 0.25,
            friction: 0.5,
            is_sensor: false,
        }
    }

    /// Creates a solid sphere collider.
    #[must_use]
    pub const fn sphere(radius: f32) -> Self {
        Self {
            shape: ColliderShape3D::Sphere { radius },
            restitution: 0.55,
            friction: 0.35,
            is_sensor: false,
        }
    }

    /// Creates a solid Y-axis capsule collider.
    #[must_use]
    pub const fn capsule_y(half_height: f32, radius: f32) -> Self {
        Self {
            shape: ColliderShape3D::Capsule {
                half_height,
                radius,
            },
            restitution: 0.2,
            friction: 0.5,
            is_sensor: false,
        }
    }

    /// Sets restitution (`bounciness`).
    #[must_use]
    pub const fn with_restitution(mut self, restitution: f32) -> Self {
        self.restitution = restitution;
        self
    }

    /// Sets surface friction.
    #[must_use]
    pub const fn with_friction(mut self, friction: f32) -> Self {
        self.friction = friction;
        self
    }
}

/// 3D collision event emitted during [`crate::PhysicsWorld3D::step`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionEvent3D {
    /// Two 3D colliders started touching or overlapping.
    Started {
        /// First entity involved.
        entity_a: Entity,
        /// Second entity involved.
        entity_b: Entity,
    },
    /// Two 3D colliders separated.
    Stopped {
        /// First entity involved.
        entity_a: Entity,
        /// Second entity involved.
        entity_b: Entity,
    },
}

/// Result of a 3D raycast query against [`crate::PhysicsWorld3D`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaycastHit3D {
    /// Entity hit by the ray.
    pub entity: Entity,
    /// World-space hit point.
    pub point: Vec3,
    /// Outward surface normal at the hit point.
    pub normal: Vec3,
    /// Distance from ray origin to the hit point.
    pub distance: f32,
}
