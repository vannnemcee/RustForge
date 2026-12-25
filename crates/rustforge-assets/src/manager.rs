//! Centralized asset references, metadata registry, deduplicated CPU caching,
//! directory scanning, and validated asset importing for RustForge Engine.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::error::{AssetError, AssetResult};
use crate::model::ModelData;
use crate::texture::ImageData;

/// Deterministic 64-bit asset identifier derived from a normalized asset path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AssetId(pub u64);

impl AssetId {
    /// Computes a deterministic 64-bit FNV-1a hash from a normalized asset path string.
    #[must_use]
    pub fn from_path(path: impl AsRef<Path>) -> Self {
        let normalized = normalize_asset_path(path.as_ref());
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in normalized.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        Self(hash)
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:016X}", self.0)
    }
}

/// Logical category of an engine or project asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AssetKind {
    /// 2D texture or sprite image (`.png`, `.jpg`, `.jpeg`).
    Texture,
    /// 3D model mesh/material archive (`.glb`, `.gltf`).
    Model3D,
    /// Serialized scene file (`.ron`, `.json`).
    Scene,
    /// WGSL shader source (`.wgsl`).
    Shader,
    /// Audio clip (`.wav`, `.ogg`, `.mp3`, `.flac`).
    Audio,
    /// Unclassified file type.
    Unknown,
}

impl AssetKind {
    /// Classifies an asset from its lowercase file extension (without leading dot).
    #[must_use]
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "png" | "jpg" | "jpeg" => Self::Texture,
            "glb" | "gltf" => Self::Model3D,
            "ron" | "json" => Self::Scene,
            "wgsl" => Self::Shader,
            "wav" | "ogg" | "mp3" | "flac" => Self::Audio,
            _ => Self::Unknown,
        }
    }

    /// Classifies an asset from a file path's extension.
    #[must_use]
    pub fn from_path(path: &Path) -> Self {
        path.extension()
            .and_then(|e| e.to_str())
            .map_or(Self::Unknown, Self::from_extension)
    }

    /// Returns the conventional subdirectory under `assets/` for importing this asset kind.
    #[must_use]
    pub const fn default_subdir(self) -> &'static str {
        match self {
            Self::Texture => "textures",
            Self::Model3D => "models",
            Self::Scene => "scenes",
            Self::Shader => "shaders",
            Self::Audio => "audio",
            Self::Unknown => "misc",
        }
    }

    /// Short human-readable label for UI display.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Texture => "Texture",
            Self::Model3D => "3D Model",
            Self::Scene => "Scene",
            Self::Shader => "Shader",
            Self::Audio => "Audio",
            Self::Unknown => "File",
        }
    }
}

/// Serializable typed reference to an asset tracked by [`AssetManager`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetRef {
    /// Deterministic identifier of the referenced asset.
    pub id: AssetId,
    /// Normalized forward-slash path to the asset.
    pub path: String,
    /// Logical asset category.
    pub kind: AssetKind,
}

impl AssetRef {
    /// Builds an [`AssetRef`] from a filesystem path.
    #[must_use]
    pub fn from_path(path: impl AsRef<Path>) -> Self {
        let path_ref = path.as_ref();
        let normalized = normalize_asset_path(path_ref);
        Self {
            id: AssetId::from_path(&normalized),
            kind: AssetKind::from_path(path_ref),
            path: normalized,
        }
    }
}

/// Cached inspection metadata for a registered project asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetMetadata {
    /// Deterministic asset ID.
    pub id: AssetId,
    /// Display file name.
    pub name: String,
    /// Normalized path string.
    pub path: String,
    /// Asset category.
    pub kind: AssetKind,
    /// File size on disk in bytes.
    pub size_bytes: u64,
    /// Decoded `(width, height)` for textures once loaded.
    pub image_dimensions: Option<(u32, u32)>,
    /// Mesh primitive count for 3D models once loaded.
    pub mesh_count: Option<usize>,
    /// Total triangle count across all meshes for 3D models once loaded.
    pub triangle_count: Option<usize>,
    /// Total vertex count across all meshes for 3D models once loaded.
    pub vertex_count: Option<usize>,
    /// Material count for 3D models once loaded.
    pub material_count: Option<usize>,
}

/// Runtime telemetry snapshot of [`AssetManager`] caching activity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AssetCacheStats {
    /// Total discovered/registered assets in metadata registry.
    pub registered_assets: usize,
    /// Number of decoded RGBA8 textures currently resident in CPU cache.
    pub cached_textures: usize,
    /// Number of parsed glTF/GLB models currently resident in CPU cache.
    pub cached_models: usize,
    /// Cumulative cache hits across `load_texture` and `load_model`.
    pub cache_hits: u64,
    /// Cumulative cache misses resulting in disk decoding.
    pub cache_misses: u64,
}

/// Normalizes a path to lowercase-safe forward slashes without leading `./`.
#[must_use]
pub fn normalize_asset_path(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    raw.strip_prefix("./").unwrap_or(&raw).to_owned()
}

/// Centralized asset registry, deduplicated CPU cache, and validated importer.
#[derive(Debug, Default)]
pub struct AssetManager {
    metadata: HashMap<AssetId, AssetMetadata>,
    textures: HashMap<AssetId, Arc<ImageData>>,
    models: HashMap<AssetId, Arc<ModelData>>,
    cache_hits: u64,
    cache_misses: u64,
}

impl AssetManager {
    /// Creates an empty [`AssetManager`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a path in the metadata registry (reading file size if present on disk).
    pub fn register_path(&mut self, path: impl AsRef<Path>) -> AssetRef {
        let path_ref = path.as_ref();
        let asset_ref = AssetRef::from_path(path_ref);
        let size_bytes = std::fs::metadata(path_ref).map_or(0, |m| m.len());
        let name = path_ref
            .file_name()
            .map_or_else(|| asset_ref.path.clone(), |n| n.to_string_lossy().into_owned());

        self.metadata
            .entry(asset_ref.id)
            .and_modify(|meta| {
                meta.size_bytes = size_bytes;
                meta.path = asset_ref.path.clone();
            })
            .or_insert_with(|| AssetMetadata {
                id: asset_ref.id,
                name,
                path: asset_ref.path.clone(),
                kind: asset_ref.kind,
                size_bytes,
                image_dimensions: None,
                mesh_count: None,
                triangle_count: None,
                vertex_count: None,
                material_count: None,
            });
        asset_ref
    }

    /// Recursively scans `dir` and registers all non-hidden asset files into the registry.
    pub fn scan_directory(&mut self, dir: impl AsRef<Path>) -> usize {
        let mut count = 0usize;
        self.scan_recursive(dir.as_ref(), &mut count);
        count
    }

    fn scan_recursive(&mut self, dir: &Path, count: &mut usize) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with('.'))
            {
                continue;
            }
            if path.is_dir() {
                self.scan_recursive(&path, count);
            } else {
                self.register_path(&path);
                *count += 1;
            }
        }
    }

    /// Loads a PNG/JPG texture from `path`, returning a cached [`Arc<ImageData>`] on repeat calls.
    ///
    /// # Errors
    ///
    /// Returns [`AssetError`] if the image cannot be read or decoded.
    pub fn load_texture(&mut self, path: impl AsRef<Path>) -> AssetResult<Arc<ImageData>> {
        let path_ref = path.as_ref();
        let asset_ref = self.register_path(path_ref);

        if let Some(cached) = self.textures.get(&asset_ref.id) {
            self.cache_hits = self.cache_hits.saturating_add(1);
            return Ok(Arc::clone(cached));
        }

        self.cache_misses = self.cache_misses.saturating_add(1);
        let decoded = ImageData::load_from_file(path_ref)?;
        if let Some(meta) = self.metadata.get_mut(&asset_ref.id) {
            meta.image_dimensions = Some((decoded.width(), decoded.height()));
        }
        let shared = Arc::new(decoded);
        self.textures.insert(asset_ref.id, Arc::clone(&shared));
        Ok(shared)
    }

    /// Loads a glTF/GLB 3D model from `path`, returning a cached [`Arc<ModelData>`] on repeat calls.
    ///
    /// # Errors
    ///
    /// Returns [`AssetError`] if the file cannot be read or imported as a valid glTF/GLB model.
    pub fn load_model(&mut self, path: impl AsRef<Path>) -> AssetResult<Arc<ModelData>> {
        let path_ref = path.as_ref();
        let asset_ref = self.register_path(path_ref);

        if let Some(cached) = self.models.get(&asset_ref.id) {
            self.cache_hits = self.cache_hits.saturating_add(1);
            return Ok(Arc::clone(cached));
        }

        self.cache_misses = self.cache_misses.saturating_add(1);
        let model = ModelData::load_from_file(path_ref)?;
        if let Some(meta) = self.metadata.get_mut(&asset_ref.id) {
            let tri_count: usize = model.meshes.iter().map(|m| m.indices.len() / 3).sum();
            let vert_count: usize = model.meshes.iter().map(|m| m.vertices.len()).sum();
            meta.mesh_count = Some(model.meshes.len());
            meta.triangle_count = Some(tri_count);
            meta.vertex_count = Some(vert_count);
            meta.material_count = Some(model.materials.len());
        }
        let shared = Arc::new(model);
        self.models.insert(asset_ref.id, Arc::clone(&shared));
        Ok(shared)
    }

    /// Validates an external asset file, copies it into `<dest_assets_root>/<subdir>/`,
    /// registers its metadata, and pre-warms the CPU cache for textures and 3D models.
    ///
    /// # Errors
    ///
    /// Returns [`AssetError`] if the file does not exist, has an unsupported type,
    /// fails decoding validation, or cannot be copied.
    pub fn import_file(
        &mut self,
        source_path: impl AsRef<Path>,
        dest_assets_root: impl AsRef<Path>,
    ) -> AssetResult<AssetRef> {
        let src = source_path.as_ref();
        let kind = AssetKind::from_path(src);
        let ext = src
            .extension()
            .map(|e| e.to_string_lossy().into_owned())
            .unwrap_or_default();

        if kind == AssetKind::Unknown {
            return Err(AssetError::UnsupportedAssetType {
                path: src.to_path_buf(),
                extension: ext,
            });
        }

        // Validate decodability before copying into the project assets folder.
        let preloaded_tex = if kind == AssetKind::Texture {
            Some(Arc::new(ImageData::load_from_file(src)?))
        } else {
            None
        };
        let preloaded_model = if kind == AssetKind::Model3D {
            Some(Arc::new(ModelData::load_from_file(src)?))
        } else {
            None
        };

        let target_dir = dest_assets_root.as_ref().join(kind.default_subdir());
        std::fs::create_dir_all(&target_dir).map_err(|source| AssetError::Io {
            path: target_dir.clone(),
            source,
        })?;

        let file_name = src
            .file_name()
            .ok_or_else(|| AssetError::UnsupportedAssetType {
                path: src.to_path_buf(),
                extension: ext.clone(),
            })?;
        let dest_path = target_dir.join(file_name);

        if src != dest_path {
            std::fs::copy(src, &dest_path).map_err(|source| AssetError::Io {
                path: dest_path.clone(),
                source,
            })?;
        }

        let asset_ref = self.register_path(&dest_path);
        if let Some(tex) = preloaded_tex {
            if let Some(meta) = self.metadata.get_mut(&asset_ref.id) {
                meta.image_dimensions = Some((tex.width(), tex.height()));
            }
            self.textures.insert(asset_ref.id, tex);
        }
        if let Some(model) = preloaded_model {
            if let Some(meta) = self.metadata.get_mut(&asset_ref.id) {
                meta.mesh_count = Some(model.meshes.len());
                meta.triangle_count = Some(model.meshes.iter().map(|m| m.indices.len() / 3).sum());
                meta.vertex_count = Some(model.meshes.iter().map(|m| m.vertices.len()).sum());
                meta.material_count = Some(model.materials.len());
            }
            self.models.insert(asset_ref.id, model);
        }

        Ok(asset_ref)
    }

    /// Returns cached [`ImageData`] by [`AssetId`] without touching disk.
    #[must_use]
    pub fn get_cached_texture(&self, id: AssetId) -> Option<Arc<ImageData>> {
        self.textures.get(&id).cloned()
    }

    /// Returns cached [`ModelData`] by [`AssetId`] without touching disk.
    #[must_use]
    pub fn get_cached_model(&self, id: AssetId) -> Option<Arc<ModelData>> {
        self.models.get(&id).cloned()
    }

    /// Returns `true` if the asset identified by `id` is currently resident in CPU cache.
    #[must_use]
    pub fn is_cached(&self, id: AssetId) -> bool {
        self.textures.contains_key(&id) || self.models.contains_key(&id)
    }

    /// Returns registered [`AssetMetadata`] for an [`AssetId`].
    #[must_use]
    pub fn metadata(&self, id: AssetId) -> Option<&AssetMetadata> {
        self.metadata.get(&id)
    }

    /// Returns registered [`AssetMetadata`] for a path.
    #[must_use]
    pub fn metadata_for_path(&self, path: impl AsRef<Path>) -> Option<&AssetMetadata> {
        let id = AssetId::from_path(path);
        self.metadata.get(&id)
    }

    /// Evicts a single asset from the CPU caches (forcing a reload on next request).
    pub fn invalidate(&mut self, path: impl AsRef<Path>) -> bool {
        let id = AssetId::from_path(path);
        self.textures.remove(&id).is_some() | self.models.remove(&id).is_some()
    }

    /// Clears all cached textures and models while preserving registered metadata.
    pub fn clear_cache(&mut self) {
        self.textures.clear();
        self.models.clear();
    }

    /// Returns current cache hit/miss and entry count statistics.
    #[must_use]
    pub fn stats(&self) -> AssetCacheStats {
        AssetCacheStats {
            registered_assets: self.metadata.len(),
            cached_textures: self.textures.len(),
            cached_models: self.models.len(),
            cache_hits: self.cache_hits,
            cache_misses: self.cache_misses,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_asset_id_normalizes_separators() {
        let a = AssetId::from_path("assets\\models\\pyramid.glb");
        let b = AssetId::from_path("./assets/models/pyramid.glb");
        let c = AssetId::from_path("assets/models/pyramid.glb");
        assert_eq!(a, b);
        assert_eq!(b, c);
    }

    #[test]
    fn caches_and_deduplicates_texture_and_model_loads() {
        let temp_dir = std::env::temp_dir().join("rustforge_asset_mgr_cache_test");
        let _ = std::fs::create_dir_all(&temp_dir);
        let tex_path = temp_dir.join("test_tex.png");
        let glb_path = temp_dir.join("test_pyramid.glb");

        ImageData::checkerboard(16, 16, 4, [255, 0, 0, 255], [0, 0, 255, 255])
            .save_png(&tex_path)
            .expect("save png");
        std::fs::write(&glb_path, ModelData::build_sample_pyramid_glb()).expect("save glb");

        let mut mgr = AssetManager::new();
        let t1 = mgr.load_texture(&tex_path).expect("load tex 1");
        let t2 = mgr.load_texture(&tex_path).expect("load tex 2");
        assert!(Arc::ptr_eq(&t1, &t2));

        let m1 = mgr.load_model(&glb_path).expect("load model 1");
        let m2 = mgr.load_model(&glb_path).expect("load model 2");
        assert!(Arc::ptr_eq(&m1, &m2));

        let stats = mgr.stats();
        assert_eq!(stats.cached_textures, 1);
        assert_eq!(stats.cached_models, 1);
        assert_eq!(stats.cache_misses, 2);
        assert_eq!(stats.cache_hits, 2);

        let meta = mgr.metadata_for_path(&glb_path).expect("model metadata");
        assert_eq!(meta.mesh_count, Some(1));
        assert_eq!(meta.triangle_count, Some(6));

        assert!(mgr.invalidate(&tex_path));
        assert_eq!(mgr.stats().cached_textures, 0);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn imports_valid_assets_into_category_subdirs_and_rejects_unknown() {
        let temp_root = std::env::temp_dir().join("rustforge_asset_import_test");
        let src_dir = temp_root.join("src");
        let dst_dir = temp_root.join("assets");
        let _ = std::fs::remove_dir_all(&temp_root);
        std::fs::create_dir_all(&src_dir).expect("mkdir src");

        let src_png = src_dir.join("hero.png");
        ImageData::default_sprite_sheet()
            .save_png(&src_png)
            .expect("write png");

        let src_glb = src_dir.join("relic.glb");
        std::fs::write(&src_glb, ModelData::build_sample_pyramid_glb()).expect("write glb");

        let src_bad = src_dir.join("notes.xyz");
        std::fs::write(&src_bad, b"unsupported").expect("write bad");

        let mut mgr = AssetManager::new();
        let imported_tex = mgr.import_file(&src_png, &dst_dir).expect("import png");
        assert_eq!(imported_tex.kind, AssetKind::Texture);
        assert!(dst_dir.join("textures").join("hero.png").exists());
        assert!(mgr.is_cached(imported_tex.id));

        let imported_model = mgr.import_file(&src_glb, &dst_dir).expect("import glb");
        assert_eq!(imported_model.kind, AssetKind::Model3D);
        assert!(dst_dir.join("models").join("relic.glb").exists());
        assert!(mgr.is_cached(imported_model.id));

        let err = mgr.import_file(&src_bad, &dst_dir);
        assert!(matches!(err, Err(AssetError::UnsupportedAssetType { .. })));

        let _ = std::fs::remove_dir_all(&temp_root);
    }
}
