//! Dedicated 2D rendering pipeline (orthographic camera, pixel-perfect mode, textures,
//! sprite sheets, alpha blending, sorting layers/Z-order, sprite batching, layered
//! tilemaps, 2D dynamic lighting, and 2D particle emitters) for RustForge Engine.

pub mod batch;
pub mod camera;
pub mod error;
pub mod lighting;
pub mod particles;
pub mod renderer;
pub mod sprite;
pub mod texture;
pub mod tilemap;

pub use batch::{BatchStats, SpriteBatch, SpriteBatcher, SpriteVertex};
pub use camera::Camera2D;
pub use error::{Renderer2DError, Renderer2DResult};
pub use lighting::{Lighting2D, MAX_LIGHTS_2D, PointLight2D};
pub use particles::ParticleEmitter2D;
pub use renderer::Renderer2D;
pub use sprite::{Sprite, SpriteDrawCommand};
pub use texture::{Texture2D, TextureFilter, TextureHandle};
pub use tilemap::{TileCell, TileLayer, Tilemap2D};
