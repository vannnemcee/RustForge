//! Dedicated 3D rendering pipeline (Cook-Torrance PBR materials, albedo texture mapping,
//! procedural atmospheric skybox, directional/point/spot lighting, depth testing,
//! back-face culling, perspective/orthographic camera, and glTF/GLB mesh upload).

pub mod camera;
pub mod light;
pub mod material;
pub mod mesh;
pub mod renderer;
pub mod texture;

pub use camera::{Camera3D, Projection3D};
pub use light::{DirectionalLight, PointLight, SceneLighting, SpotLight};
pub use material::{Material3D, MaterialHandle, MeshRenderer3D};
pub use mesh::{GpuMesh, MeshData, MeshHandle, MeshVertex};
pub use renderer::{Render3DStats, Renderer3D};
pub use texture::{Texture3D, Texture3DHandle};
