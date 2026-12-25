//! 2D rigid body physics, box/circle colliders, collision events, gravity, and
//! raycasting powered by **Rapier2D**.

pub mod types;
pub mod world;

pub use types::{
    Collider2D, ColliderShape2D, CollisionEvent2D, RaycastHit2D, RigidBody2D, RigidBodyType2D,
};
pub use world::PhysicsWorld2D;
