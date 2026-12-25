//! Asset loading, PNG/JPG texture decoding, sprite sheet UV slicing, and glTF/GLB
//! 3D model importing for RustForge Engine.

pub mod error;
pub mod manager;
pub mod model;
pub mod sprite_sheet;
pub mod texture;

pub use error::{AssetError, AssetResult};
pub use manager::{
    AssetCacheStats, AssetId, AssetKind, AssetManager, AssetMetadata, AssetRef,
    normalize_asset_path,
};
pub use model::{ImportedMaterial, ImportedMesh, ImportedVertex, ModelData};
pub use sprite_sheet::SpriteSheet;
pub use texture::ImageData;
