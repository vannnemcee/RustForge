//! Shared Entity Component System (ECS), parent-child transform hierarchy, [`Scene`]
//! management, and versioned RON/JSON serialization for RustForge Engine.

pub mod components;
pub mod ecs;
pub mod entity;
pub mod error;
pub mod hierarchy;
pub mod scene;
pub mod serialization;

pub use components::{
    Active, CameraComponent, Children, GlobalTransform, LightComponent, LightKind, MeshComponent3D,
    Name, Parent, Primitive3D, ScriptComponent, SpriteComponent2D, Tag,
};
pub use ecs::{Component, World};
pub use entity::Entity;
pub use error::{SceneError, SceneResult};
pub use rustforge_core::Transform;
pub use scene::{GameObjectKind, Scene};
pub use serialization::{SCENE_FORMAT_VERSION, SceneDocument, SceneFormat, SerializedEntity};
