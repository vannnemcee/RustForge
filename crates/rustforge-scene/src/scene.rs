//! High-level [`Scene`] container and standard 2D/3D GameObject factory presets.

use rustforge_core::{Color, Transform, WorkspaceMode};

use crate::components::{
    Active, CameraComponent, LightComponent, MeshComponent3D, Name, Primitive3D, SpriteComponent2D,
    Tag,
};
use crate::ecs::World;
use crate::entity::Entity;
use crate::error::SceneResult;

/// Standard GameObject presets creatable from the editor or code (2D & 3D).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameObjectKind {
    /// Empty GameObject carrying `Name`, `Transform`, and `Active`.
    Empty,
    /// 2D Sprite object.
    Sprite2D,
    /// 2D Orthographic Camera object.
    Camera2D,
    /// 2D Radial Light object.
    Light2D,
    /// 3D Cube primitive.
    Cube3D,
    /// 3D UV Sphere primitive.
    Sphere3D,
    /// 3D Ground Plane primitive.
    Plane3D,
    /// 3D Cylinder primitive.
    Cylinder3D,
    /// 3D Capsule primitive.
    Capsule3D,
    /// 3D Perspective Camera object.
    Camera3D,
    /// 3D Directional Light object.
    DirectionalLight3D,
    /// 3D Point Light object.
    PointLight3D,
    /// 3D Spot Light object.
    SpotLight3D,
}

/// Top-level scene document holding scene metadata and its ECS [`World`].
#[derive(Debug)]
pub struct Scene {
    /// Human-readable scene name.
    pub name: String,
    /// Default editing workspace mode (`Mode2D` or `Mode3D`).
    pub mode: WorkspaceMode,
    /// Underlying ECS world storing entities, hierarchy, and components.
    pub world: World,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new("Untitled Scene", WorkspaceMode::Mode3D)
    }
}

impl Scene {
    /// Creates an empty [`Scene`] with the given `name` and default [`WorkspaceMode`].
    #[must_use]
    pub fn new(name: impl Into<String>, mode: WorkspaceMode) -> Self {
        Self {
            name: name.into(),
            mode,
            world: World::new(),
        }
    }

    /// Creates an empty GameObject with `Name`, identity `Transform`, and `Active(true)`.
    pub fn create_empty(&mut self, name: impl Into<String>) -> Entity {
        let entity = self.world.spawn();
        self.world.insert_component(entity, Name::new(name));
        self.world.insert_component(entity, Transform::IDENTITY);
        self.world.insert_component(entity, Active(true));
        entity
    }

    /// Creates a pre-configured 2D or 3D GameObject according to `kind`.
    pub fn create_object(&mut self, name: impl Into<String>, kind: GameObjectKind) -> Entity {
        let entity = self.create_empty(name);

        match kind {
            GameObjectKind::Empty => {}
            GameObjectKind::Sprite2D => {
                self.world
                    .insert_component(entity, SpriteComponent2D::default());
            }
            GameObjectKind::Camera2D => {
                self.world.insert_component(entity, Tag::new("MainCamera"));
                self.world
                    .insert_component(entity, CameraComponent::default_2d());
            }
            GameObjectKind::Light2D => {
                self.world
                    .insert_component(entity, LightComponent::light_2d());
            }
            GameObjectKind::Cube3D => {
                self.world.insert_component(
                    entity,
                    MeshComponent3D::primitive(Primitive3D::Cube, Color::rgb(0.85, 0.45, 0.22)),
                );
            }
            GameObjectKind::Sphere3D => {
                self.world.insert_component(
                    entity,
                    MeshComponent3D::primitive(Primitive3D::Sphere, Color::rgb(0.28, 0.78, 0.94)),
                );
            }
            GameObjectKind::Plane3D => {
                self.world.insert_component(
                    entity,
                    MeshComponent3D::primitive(Primitive3D::Plane, Color::rgb(0.28, 0.31, 0.38)),
                );
            }
            GameObjectKind::Cylinder3D => {
                self.world.insert_component(
                    entity,
                    MeshComponent3D::primitive(Primitive3D::Cylinder, Color::rgb(0.24, 0.76, 0.48)),
                );
            }
            GameObjectKind::Capsule3D => {
                self.world.insert_component(
                    entity,
                    MeshComponent3D::primitive(Primitive3D::Capsule, Color::rgb(0.66, 0.45, 0.94)),
                );
            }
            GameObjectKind::Camera3D => {
                self.world.insert_component(entity, Tag::new("MainCamera"));
                self.world
                    .insert_component(entity, Transform::from_xyz(0.0, 2.0, 5.0));
                self.world
                    .insert_component(entity, CameraComponent::default_3d());
            }
            GameObjectKind::DirectionalLight3D => {
                self.world
                    .insert_component(entity, LightComponent::directional());
            }
            GameObjectKind::PointLight3D => {
                self.world.insert_component(
                    entity,
                    LightComponent::point(Color::rgb(0.35, 0.78, 1.0), 2.2, 14.0),
                );
            }
            GameObjectKind::SpotLight3D => {
                self.world.insert_component(entity, LightComponent::spot());
            }
        }

        entity
    }

    /// Attaches `child` beneath `parent` in this scene's hierarchy.
    ///
    /// # Errors
    ///
    /// Returns [`crate::SceneError::EntityNotFound`] or [`crate::SceneError::CycleDetected`].
    pub fn set_parent(&mut self, child: Entity, parent: Entity) -> SceneResult<()> {
        self.world.set_parent(child, parent)
    }

    /// Detaches `child` from its current parent.
    pub fn remove_parent(&mut self, child: Entity) -> bool {
        self.world.remove_parent(child)
    }

    /// Deletes `entity` and all of its descendants from the scene.
    pub fn delete_entity(&mut self, entity: Entity) -> usize {
        self.world.despawn_recursive(entity)
    }

    /// Propagates local transforms across the parent-child hierarchy into `GlobalTransform`.
    pub fn update_global_transforms(&mut self) {
        self.world.propagate_transforms();
    }

    /// Returns the number of live entities in this scene.
    #[must_use]
    pub const fn entity_count(&self) -> usize {
        self.world.entity_count()
    }
}
