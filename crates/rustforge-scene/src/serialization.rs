//! Versioned RON and JSON scene serialization and deserialization.

use std::path::Path;

use rustforge_core::{Transform, WorkspaceMode};
use serde::{Deserialize, Serialize};

use crate::components::{
    Active, CameraComponent, LightComponent, MeshComponent3D, Name, ScriptComponent,
    SpriteComponent2D, Tag,
};
use crate::entity::Entity;
use crate::error::{SceneError, SceneResult};
use crate::scene::Scene;

/// Current serialized scene schema version.
pub const SCENE_FORMAT_VERSION: u32 = 1;

/// Supported human-readable scene file formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneFormat {
    /// Rusty Object Notation (`.ron`) — default RustForge scene format.
    Ron,
    /// JavaScript Object Notation (`.json`).
    Json,
}

impl SceneFormat {
    /// Infers [`SceneFormat`] from a file extension (`.json` -> `Json`, otherwise `Ron`).
    #[must_use]
    pub fn from_path(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("json") => Self::Json,
            _ => Self::Ron,
        }
    }
}

/// Serializable representation of a single entity and its attached scene components.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SerializedEntity {
    /// Display name.
    pub name: String,
    /// Optional logical tag.
    pub tag: Option<String>,
    /// Active flag.
    pub active: bool,
    /// Optional index of this entity's parent inside [`SceneDocument::entities`].
    pub parent: Option<usize>,
    /// Local spatial transform.
    pub transform: Transform,
    /// Optional 2D sprite component descriptor.
    pub sprite_2d: Option<SpriteComponent2D>,
    /// Optional 3D mesh/material component descriptor.
    pub mesh_3d: Option<MeshComponent3D>,
    /// Optional 2D/3D camera component descriptor.
    pub camera: Option<CameraComponent>,
    /// Optional 2D/3D light component descriptor.
    pub light: Option<LightComponent>,
    /// Optional attached ForgeScript (`.rf`) behavior component.
    #[serde(default)]
    pub script: Option<ScriptComponent>,
}

/// Versioned, self-contained scene snapshot suitable for saving to disk or cloning for
/// isolated Play Mode runtime execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneDocument {
    /// Schema version (`SCENE_FORMAT_VERSION`).
    pub format_version: u32,
    /// Scene display name.
    pub name: String,
    /// Default workspace mode (`Mode2D` or `Mode3D`).
    pub mode: WorkspaceMode,
    /// Entities serialized in top-down hierarchy order (parents precede children).
    pub entities: Vec<SerializedEntity>,
}

impl Scene {
    /// Captures a deterministic, versioned [`SceneDocument`] snapshot of this scene.
    #[must_use]
    pub fn to_document(&self) -> SceneDocument {
        let mut entities = Vec::with_capacity(self.world.entity_count());
        let roots = self.world.root_entities();

        for root in roots {
            self.collect_serialized_subtree(root, None, &mut entities);
        }

        SceneDocument {
            format_version: SCENE_FORMAT_VERSION,
            name: self.name.clone(),
            mode: self.mode,
            entities,
        }
    }

    fn collect_serialized_subtree(
        &self,
        entity: Entity,
        parent_index: Option<usize>,
        out: &mut Vec<SerializedEntity>,
    ) {
        if !self.world.is_alive(entity) {
            return;
        }

        let current_index = out.len();
        let name = self
            .world
            .get_component::<Name>(entity)
            .map_or_else(|| format!("Entity {}", entity.id()), |n| n.0.clone());
        let tag = self.world.get_component::<Tag>(entity).map(|t| t.0.clone());
        let active = self
            .world
            .get_component::<Active>(entity)
            .is_none_or(|a| a.0);
        let transform = self
            .world
            .get_component::<Transform>(entity)
            .copied()
            .unwrap_or(Transform::IDENTITY);
        let sprite_2d = self
            .world
            .get_component::<SpriteComponent2D>(entity)
            .cloned();
        let mesh_3d = self.world.get_component::<MeshComponent3D>(entity).cloned();
        let camera = self.world.get_component::<CameraComponent>(entity).copied();
        let light = self.world.get_component::<LightComponent>(entity).copied();
        let script = self.world.get_component::<ScriptComponent>(entity).cloned();

        out.push(SerializedEntity {
            name,
            tag,
            active,
            parent: parent_index,
            transform,
            sprite_2d,
            mesh_3d,
            camera,
            light,
            script,
        });

        for &child in self.world.children_of(entity) {
            self.collect_serialized_subtree(child, Some(current_index), out);
        }
    }

    /// Reconstructs a live [`Scene`] from a [`SceneDocument`] and propagates global transforms.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::UnsupportedFormatVersion`], [`SceneError::InvalidParentIndex`],
    /// or [`SceneError::CycleDetected`] if the document is malformed.
    pub fn from_document(doc: &SceneDocument) -> SceneResult<Self> {
        if doc.format_version != SCENE_FORMAT_VERSION {
            return Err(SceneError::UnsupportedFormatVersion {
                found: doc.format_version,
                supported: SCENE_FORMAT_VERSION,
            });
        }

        let mut scene = Self::new(&doc.name, doc.mode);
        let mut spawned = Vec::with_capacity(doc.entities.len());

        for item in &doc.entities {
            let entity = scene.world.spawn();
            scene.world.insert_component(entity, Name::new(&item.name));
            if let Some(tag) = &item.tag {
                scene.world.insert_component(entity, Tag::new(tag));
            }
            scene.world.insert_component(entity, Active(item.active));
            scene.world.insert_component(entity, item.transform);
            if let Some(sprite) = &item.sprite_2d {
                scene.world.insert_component(entity, sprite.clone());
            }
            if let Some(mesh) = &item.mesh_3d {
                scene.world.insert_component(entity, mesh.clone());
            }
            if let Some(camera) = item.camera {
                scene.world.insert_component(entity, camera);
            }
            if let Some(light) = item.light {
                scene.world.insert_component(entity, light);
            }
            if let Some(script) = &item.script {
                scene.world.insert_component(entity, script.clone());
            }
            spawned.push(entity);
        }

        for (entity_index, item) in doc.entities.iter().enumerate() {
            if let Some(parent_index) = item.parent {
                let Some(&parent_entity) = spawned.get(parent_index) else {
                    return Err(SceneError::InvalidParentIndex {
                        entity_index,
                        parent_index,
                    });
                };
                scene.set_parent(spawned[entity_index], parent_entity)?;
            }
        }

        scene.update_global_transforms();
        Ok(scene)
    }

    /// Serializes this scene into a pretty-printed RON string.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::RonSerialize`] on serialization failure.
    pub fn to_ron_string(&self) -> SceneResult<String> {
        let doc = self.to_document();
        let pretty = ron::ser::PrettyConfig::new()
            .depth_limit(6)
            .separate_tuple_members(false)
            .enumerate_arrays(false);
        Ok(ron::ser::to_string_pretty(&doc, pretty)?)
    }

    /// Deserializes a [`Scene`] from a RON string.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::RonDeserialize`] or document validation errors.
    pub fn from_ron_str(source: &str) -> SceneResult<Self> {
        let doc: SceneDocument = ron::from_str(source)?;
        Self::from_document(&doc)
    }

    /// Serializes this scene into a pretty-printed JSON string.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::Json`] on serialization failure.
    pub fn to_json_string(&self) -> SceneResult<String> {
        let doc = self.to_document();
        Ok(serde_json::to_string_pretty(&doc)?)
    }

    /// Deserializes a [`Scene`] from a JSON string.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::Json`] or document validation errors.
    pub fn from_json_str(source: &str) -> SceneResult<Self> {
        let doc: SceneDocument = serde_json::from_str(source)?;
        Self::from_document(&doc)
    }

    /// Saves this scene to `path`, creating parent directories and selecting RON or JSON
    /// automatically from the file extension.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::Io`] or serialization errors.
    pub fn save_to_file(&self, path: impl AsRef<Path>) -> SceneResult<()> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|source| SceneError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
        }

        let content = match SceneFormat::from_path(path_ref) {
            SceneFormat::Ron => self.to_ron_string()?,
            SceneFormat::Json => self.to_json_string()?,
        };

        std::fs::write(path_ref, content).map_err(|source| SceneError::Io {
            path: path_ref.to_path_buf(),
            source,
        })
    }

    /// Loads a [`Scene`] from `path`, selecting RON or JSON from the file extension.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::Io`] or deserialization errors.
    pub fn load_from_file(path: impl AsRef<Path>) -> SceneResult<Self> {
        let path_ref = path.as_ref();
        let content = std::fs::read_to_string(path_ref).map_err(|source| SceneError::Io {
            path: path_ref.to_path_buf(),
            source,
        })?;

        match SceneFormat::from_path(path_ref) {
            SceneFormat::Ron => Self::from_ron_str(&content),
            SceneFormat::Json => Self::from_json_str(&content),
        }
    }
}

#[cfg(test)]
mod tests {
    use rustforge_core::Vec3;

    use crate::scene::GameObjectKind;

    use super::*;

    fn build_sample_scene() -> Scene {
        let mut scene = Scene::new("Demo Hybrid Scene", WorkspaceMode::Mode3D);
        let cam = scene.create_object("Main Camera", GameObjectKind::Camera3D);
        let cube = scene.create_object("Parent Cube", GameObjectKind::Cube3D);
        let moon = scene.create_object("Child Moon", GameObjectKind::Sphere3D);
        let sprite = scene.create_object("HUD Icon", GameObjectKind::Sprite2D);
        let sun = scene.create_object("Sun Light", GameObjectKind::DirectionalLight3D);

        scene
            .world
            .insert_component(cube, Transform::from_xyz(2.0, 1.0, 0.0));
        scene
            .world
            .insert_component(moon, Transform::from_xyz(0.0, 3.0, 0.0));
        scene.set_parent(moon, cube).expect("moon under cube");
        scene.update_global_transforms();

        assert_eq!(scene.entity_count(), 5);
        assert!(scene.world.is_alive(cam));
        assert!(scene.world.is_alive(sprite));
        assert!(scene.world.is_alive(sun));
        scene
    }

    #[test]
    fn round_trips_scene_through_ron_and_json_preserving_hierarchy() {
        let original = build_sample_scene();

        // RON round-trip
        let ron_text = original.to_ron_string().expect("ron serialize");
        let loaded_ron = Scene::from_ron_str(&ron_text).expect("ron deserialize");
        assert_eq!(loaded_ron.name, original.name);
        assert_eq!(loaded_ron.mode, original.mode);
        assert_eq!(loaded_ron.entity_count(), original.entity_count());
        assert_eq!(loaded_ron.to_document(), original.to_document());

        // Verify propagated global transform on child after reload
        let moon_entity = loaded_ron
            .world
            .query::<Name>()
            .into_iter()
            .find(|(_, n)| n.as_str() == "Child Moon")
            .map(|(e, _)| e)
            .expect("Child Moon present");
        let moon_global = loaded_ron
            .world
            .world_transform_of(moon_entity)
            .expect("moon global transform");
        assert!((moon_global.translation - Vec3::new(2.0, 4.0, 0.0)).length() < 1e-4);

        // JSON round-trip
        let json_text = original.to_json_string().expect("json serialize");
        let loaded_json = Scene::from_json_str(&json_text).expect("json deserialize");
        assert_eq!(loaded_json.to_document(), original.to_document());
    }

    #[test]
    fn saves_and_loads_scene_file_on_disk() {
        let scene = build_sample_scene();
        let temp_dir = std::env::temp_dir().join("rustforge_milestone6_test");
        let ron_path = temp_dir.join("test_scene.ron");
        let json_path = temp_dir.join("test_scene.json");

        scene.save_to_file(&ron_path).expect("save ron");
        scene.save_to_file(&json_path).expect("save json");

        let from_ron = Scene::load_from_file(&ron_path).expect("load ron");
        let from_json = Scene::load_from_file(&json_path).expect("load json");

        assert_eq!(from_ron.to_document(), scene.to_document());
        assert_eq!(from_json.to_document(), scene.to_document());

        let _ = std::fs::remove_file(&ron_path);
        let _ = std::fs::remove_file(&json_path);
        let _ = std::fs::remove_dir(&temp_dir);
    }

    #[test]
    fn rejects_unsupported_format_version() {
        let mut doc = build_sample_scene().to_document();
        doc.format_version = 999;
        assert!(matches!(
            Scene::from_document(&doc),
            Err(SceneError::UnsupportedFormatVersion {
                found: 999,
                supported: SCENE_FORMAT_VERSION
            })
        ));
    }
}
