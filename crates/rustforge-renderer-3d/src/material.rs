//! 3D PBR material definition and ECS [`MeshRenderer3D`] component.

use rustforge_core::{Color, Handle};

use crate::mesh::MeshHandle;
use crate::texture::Texture3DHandle;

/// Generational handle referencing a [`Material3D`] stored in [`crate::Renderer3D`].
pub type MaterialHandle = Handle<Material3D>;

/// Physically-based metallic-roughness material with optional albedo texture map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material3D {
    /// Base albedo color factor.
    pub base_color: Color,
    /// Surface roughness (`0.05` = glossy, `1.0` = fully matte).
    pub roughness: f32,
    /// Metallic factor (`0.0` = dielectric, `1.0` = metal).
    pub metallic: f32,
    /// Per-material ambient occlusion / environment contribution multiplier.
    pub ambient_strength: f32,
    /// Optional GPU albedo texture multiplied with [`Self::base_color`].
    pub albedo_texture: Option<Texture3DHandle>,
}

impl Default for Material3D {
    fn default() -> Self {
        Self::from_color(Color::WHITE)
    }
}

impl Material3D {
    /// Creates a balanced dielectric material with the given base color.
    #[must_use]
    pub const fn from_color(base_color: Color) -> Self {
        Self {
            base_color,
            roughness: 0.5,
            metallic: 0.0,
            ambient_strength: 1.0,
            albedo_texture: None,
        }
    }

    /// Creates a matte dielectric material (`roughness = 0.88`, `metallic = 0.0`).
    #[must_use]
    pub const fn matte(base_color: Color) -> Self {
        Self {
            base_color,
            roughness: 0.88,
            metallic: 0.0,
            ambient_strength: 1.0,
            albedo_texture: None,
        }
    }

    /// Creates a metallic material with configurable `roughness`.
    #[must_use]
    pub fn metallic(base_color: Color, roughness: f32) -> Self {
        Self {
            base_color,
            roughness: roughness.clamp(0.05, 1.0),
            metallic: 0.85,
            ambient_strength: 1.0,
            albedo_texture: None,
        }
    }

    /// Returns a copy with custom `roughness` and `metallic` parameters.
    #[must_use]
    pub fn with_surface(mut self, roughness: f32, metallic: f32) -> Self {
        self.roughness = roughness.clamp(0.05, 1.0);
        self.metallic = metallic.clamp(0.0, 1.0);
        self
    }

    /// Attaches an albedo texture handle to this material.
    #[must_use]
    pub const fn with_albedo_texture(mut self, texture: Texture3DHandle) -> Self {
        self.albedo_texture = Some(texture);
        self
    }
}

/// ECS component attaching a 3D mesh and material to an entity carrying a [`rustforge_core::Transform`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeshRenderer3D {
    /// Handle to the GPU mesh geometry.
    pub mesh: MeshHandle,
    /// Handle to the surface material.
    pub material: MaterialHandle,
    /// Controls visibility without removing the component.
    pub visible: bool,
}

impl MeshRenderer3D {
    /// Creates a visible [`MeshRenderer3D`] pairing `mesh` and `material`.
    #[must_use]
    pub const fn new(mesh: MeshHandle, material: MaterialHandle) -> Self {
        Self {
            mesh,
            material,
            visible: true,
        }
    }
}
