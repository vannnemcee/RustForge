//! 3D rigid body physics, box/sphere/capsule colliders, collision detection, gravity,
//! and 3D raycasting powered by **Rapier3D**.

pub mod types;
pub mod world;

pub use types::{
    Collider3D, ColliderShape3D, CollisionEvent3D, RaycastHit3D, RigidBody3D, RigidBodyType3D,
};
pub use world::PhysicsWorld3D;
