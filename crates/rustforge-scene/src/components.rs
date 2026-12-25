//! Shared ECS components for hierarchy, transforms, 2D sprites, 3D meshes, cameras, and lights.

use std::collections::BTreeMap;

use rustforge_core::{Color, Mat4, Quat, Rect, Transform, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::entity::Entity;

/// Human-readable display name for an entity in the scene hierarchy and inspector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Name(pub String);

impl Name {
    /// Creates a new [`Name`] component.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    /// Returns the name string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Logical tag used for lightweight entity categorization (e.g., `"Player"`, `"MainCamera"`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag(pub String);

impl Tag {
    /// Creates a new [`Tag`] component.
    #[must_use]
    pub fn new(tag: impl Into<String>) -> Self {
        Self(tag.into())
    }

    /// Returns the tag string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Controls whether an entity participates in runtime updates and rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Active(pub bool);

impl Default for Active {
    fn default() -> Self {
        Self(true)
    }
}

/// Reference to an entity's parent inside the scene hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parent(pub Entity);

/// Ordered list of child entities attached beneath a parent entity.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Children(pub Vec<Entity>);

impl Children {
    /// Returns the ordered slice of child entities.
    #[must_use]
    pub fn as_slice(&self) -> &[Entity] {
        &self.0
    }

    /// Returns `true` if there are no child entities.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Computed world-space transform propagated from root entities down through the
/// parent-child hierarchy via [`crate::World::propagate_transforms`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GlobalTransform(pub Transform);

impl GlobalTransform {
    /// Identity world transform.
    pub const IDENTITY: Self = Self(Transform::IDENTITY);

    /// Returns the underlying world-space [`Transform`].
    #[must_use]
    pub const fn transform(self) -> Transform {
        self.0
    }

    /// Returns the world-space position vector.
    #[must_use]
    pub const fn translation(self) -> Vec3 {
        self.0.translation
    }

    /// Returns the world-space orientation quaternion.
    #[must_use]
    pub const fn rotation(self) -> Quat {
        self.0.rotation
    }

    /// Returns the world-space scale vector.
    #[must_use]
    pub const fn scale(self) -> Vec3 {
        self.0.scale
    }

    /// Computes the world-space 4x4 affine model matrix.
    #[must_use]
    pub fn to_mat4(self) -> Mat4 {
        self.0.to_mat4()
    }
}

/// Built-in 3D primitive mesh types supported natively by the scene & editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Primitive3D {
    /// Unit or scaled cube.
    Cube,
    /// UV sphere.
    Sphere,
    /// Horizontal ground plane.
    Plane,
    /// Vertical cylinder.
    Cylinder,
    /// Vertical capsule.
    Capsule,
}

/// Serializable 3D mesh & material descriptor component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeshComponent3D {
    /// Optional built-in procedural primitive.
    pub primitive: Option<Primitive3D>,
    /// Optional path to an external 3D model asset (e.g., `.glb` / `.gltf`).
    pub model_asset: Option<String>,
    /// Material base albedo color.
    pub base_color: Color,
    /// Surface roughness (`0.04..=1.0`).
    pub roughness: f32,
    /// Metallic factor (`0.0..=1.0`).
    pub metallic: f32,
    /// Visibility toggle.
    pub visible: bool,
}

impl MeshComponent3D {
    /// Creates a visible primitive 3D mesh descriptor with the given base color.
    #[must_use]
    pub const fn primitive(primitive: Primitive3D, base_color: Color) -> Self {
        Self {
            primitive: Some(primitive),
            model_asset: None,
            base_color,
            roughness: 0.45,
            metallic: 0.1,
            visible: true,
        }
    }
}

/// Serializable 2D sprite descriptor component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpriteComponent2D {
    /// Optional relative path to a PNG/JPG texture asset.
    pub texture_asset: Option<String>,
    /// Sprite quad dimensions in world units.
    pub size: Vec2,
    /// Multiplicative RGBA tint.
    pub color: Color,
    /// Normalized UV rectangle (`0.0..=1.0`).
    pub uv_rect: Rect,
    /// Coarse sorting layer.
    pub sorting_layer: i32,
    /// Fine Z-order within the layer.
    pub z_order: i32,
    /// Horizontal flip flag.
    pub flip_x: bool,
    /// Vertical flip flag.
    pub flip_y: bool,
    /// Anchor pivot (`(0.5, 0.5)` = centered).
    pub pivot: Vec2,
    /// Visibility toggle.
    pub visible: bool,
}

impl Default for SpriteComponent2D {
    fn default() -> Self {
        Self {
            texture_asset: None,
            size: Vec2::splat(64.0),
            color: Color::WHITE,
            uv_rect: Rect::UNIT,
            sorting_layer: 0,
            z_order: 0,
            flip_x: false,
            flip_y: false,
            pivot: Vec2::new(0.5, 0.5),
            visible: true,
        }
    }
}

/// Serializable camera component supporting both 2D orthographic and 3D perspective/ortho cameras.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CameraComponent {
    /// `true` for 2D orthographic cameras; `false` for 3D cameras.
    pub is_2d: bool,
    /// Vertical field of view in degrees (3D perspective).
    pub fov_y_degrees: f32,
    /// Zoom / half-height parameter for orthographic projections.
    pub orthographic_size: f32,
    /// Near clip plane distance.
    pub near: f32,
    /// Far clip plane distance.
    pub far: f32,
    /// Marks the active primary camera in the scene.
    pub primary: bool,
}

impl CameraComponent {
    /// Creates a default primary 2D camera descriptor.
    #[must_use]
    pub const fn default_2d() -> Self {
        Self {
            is_2d: true,
            fov_y_degrees: 0.0,
            orthographic_size: 1.0,
            near: -1000.0,
            far: 1000.0,
            primary: true,
        }
    }

    /// Creates a default primary 3D perspective camera descriptor.
    #[must_use]
    pub const fn default_3d() -> Self {
        Self {
            is_2d: false,
            fov_y_degrees: 45.0,
            orthographic_size: 5.0,
            near: 0.1,
            far: 500.0,
            primary: true,
        }
    }
}

/// Classification of light sources stored in a scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LightKind {
    /// Infinite-distance directional light (3D).
    Directional,
    /// Omnidirectional local point light (3D).
    Point,
    /// Cone-shaped directional spot light (3D).
    Spot,
    /// Radial 2D light source.
    Light2D,
}

/// Serializable light component for 2D and 3D scenes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LightComponent {
    /// Light category.
    pub kind: LightKind,
    /// Linear RGB light color.
    pub color: Color,
    /// Intensity multiplier.
    pub intensity: f32,
    /// Attenuation range (for Point, Spot, and 2D lights).
    pub range: f32,
    /// Inner cone half-angle in degrees (for Spot lights).
    pub inner_angle_degrees: f32,
    /// Outer cone half-angle in degrees (for Spot lights).
    pub outer_angle_degrees: f32,
}

impl LightComponent {
    /// Creates a default directional key light component.
    #[must_use]
    pub const fn directional() -> Self {
        Self {
            kind: LightKind::Directional,
            color: Color::rgb(1.0, 0.96, 0.90),
            intensity: 1.35,
            range: 0.0,
            inner_angle_degrees: 0.0,
            outer_angle_degrees: 0.0,
        }
    }

    /// Creates a default point light component.
    #[must_use]
    pub const fn point(color: Color, intensity: f32, range: f32) -> Self {
        Self {
            kind: LightKind::Point,
            color,
            intensity,
            range,
            inner_angle_degrees: 0.0,
            outer_angle_degrees: 0.0,
        }
    }

    /// Creates a default spot light component.
    #[must_use]
    pub const fn spot() -> Self {
        Self {
            kind: LightKind::Spot,
            color: Color::WHITE,
            intensity: 2.0,
            range: 16.0,
            inner_angle_degrees: 18.0,
            outer_angle_degrees: 30.0,
        }
    }

    /// Creates a default 2D radial light component.
    #[must_use]
    pub const fn light_2d() -> Self {
        Self {
            kind: LightKind::Light2D,
            color: Color::rgb(1.0, 0.92, 0.72),
            intensity: 1.0,
            range: 256.0,
            inner_angle_degrees: 0.0,
            outer_angle_degrees: 0.0,
        }
    }
}

/// Serializable ForgeScript (`.rf`) behavior component attached to any GameObject,
/// inspired by Godot's script attachment and Unity's `MonoBehaviour` component.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScriptComponent {
    /// Project-relative path to the `.rf` ForgeScript file (e.g. `"scripts/player.rf"`).
    pub script_path: String,
    /// Whether this script runs during Play Mode and standalone execution.
    pub enabled: bool,
    /// Inspector-edited numeric overrides for `export var` declarations in the script.
    #[serde(default)]
    pub float_overrides: BTreeMap<String, f32>,
}

impl Default for ScriptComponent {
    fn default() -> Self {
        Self {
            script_path: "scripts/behavior.rf".to_owned(),
            enabled: true,
            float_overrides: BTreeMap::new(),
        }
    }
}

impl ScriptComponent {
    /// Creates an enabled [`ScriptComponent`] pointing at `script_path`.
    #[must_use]
    pub fn new(script_path: impl Into<String>) -> Self {
        Self {
            script_path: script_path.into(),
            enabled: true,
            float_overrides: BTreeMap::new(),
        }
    }
}
