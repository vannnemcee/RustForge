# RustForge Engine — Asset Pipeline

> **Status:** Complete Asset Pipeline Active (`rustforge-assets` + `rustforge-editor` — Milestones 4, 8 & 11); Audio Asset Loading Scheduled for Milestone 12
> **Last Updated:** 2026-12-25

---

## 1. Directory Conventions

Built-in engine and imported assets live under `assets/`:

- `assets/models/` — 3D meshes and glTF/GLB assets (includes `pyramid.glb`)
- `assets/textures/` — PNG/JPG textures
- `assets/sprites/` — 2D sprites and sprite sheets (includes `default_sheet.png`)
- `assets/materials/` — Serialized material definitions
- `assets/audio/` — Sound effects and music files
- `assets/shaders/` — WGSL shader sources (`sprite_2d.wgsl`, `mesh_3d.wgsl`, `skybox.wgsl`)

---

## 2. Implemented Capabilities (`rustforge-assets`)

- **Textures & Sprite Sheets (`texture.rs`, `sprite_sheet.rs`):**
  - `ImageData`: PNG/JPG file & memory decoding via `image 0.25`, PNG saving, solid-white fallback, checkerboard, and default `64x64` 2x2 pixel-art sprite sheet (`assets/sprites/default_sheet.png`).
  - `SpriteSheet`: Uniform grid (`from_grid`) and margined/padded (`with_spacing`) normalized UV slicing (`uv_rect`, `uv_rect_grid`).
- **3D Models (`model.rs`):**
  - `ModelData`: glTF 2.0 & binary `.glb` importing via `gltf 1.4` (`load_from_file`, `load_from_slice`), extracting `ImportedMesh` (positions, normals with fallback computation, UVs, vertex colors, indices), `ImportedMaterial` (PBR base color, metallic, roughness, texture index), and decoded RGBA8 `ImageData` textures.
- **Asset References, Registry, Caching & Importing (`manager.rs` — Milestone 11):**
  - `AssetId`: Deterministic 64-bit FNV-1a hash of normalized forward-slash paths.
  - `AssetKind`, `AssetRef`, `AssetMetadata`, `AssetCacheStats`.
  - `AssetManager`: Recursive `scan_directory()`, deduplicated `Arc<ImageData>` texture cache (`load_texture`), deduplicated `Arc<ModelData>` model cache (`load_model`), hit/miss statistics, `invalidate()`, `clear_cache()`, and validate-before-copy `import_file()`.

---

## 3. Editor Asset Browser & GPU Caching (`rustforge-editor`)

- Two-tier caching: `AssetManager` deduplicates CPU decoded data while `WindowRunner` caches uploaded GPU `TextureHandle` and 3D `MeshHandle`/`Texture3DHandle` entries by `AssetId`.
- **Grid Thumbnail View** (`egui::TextureHandle` cached per `AssetId`) and **List View** toggle.
- **Live Asset Preview Pane:** Scaled image previews with exact dimensions, rotating 3D wireframe turntable previews for `.glb`/`.gltf` models with mesh/vertex/triangle/material stats, scene/shader previews, and cache status badges.
- **Import Asset Modal (`+ Import` / `File -> Import Asset...`):** Validates external files before copying into `assets/<category>/`, plus a one-click procedural texture generator.
