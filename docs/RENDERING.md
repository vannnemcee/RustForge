# RustForge Engine — Rendering Architecture (`v1.0.0`)

RustForge Engine renders via **`wgpu 24`** (Vulkan/DX12/Metal) and **`WGSL`** shaders, cleanly separating shared GPU orchestration from independent 2D and 3D pipelines.

---

## 1. Shared GPU Layer (`rustforge-renderer`)

- **`GpuContext`**: Initializes `wgpu::Instance`, high-performance `Adapter`, `Device`, `Queue`, and `Surface`; handles window resize, zero-size minimize safety, and swapchain recovery (`Lost`/`Outdated`/`Timeout`).
- **`ViewportTarget`**: Offscreen color render target embedded directly into the native `egui` Scene Viewport and resized dynamically to match the viewport panel's exact physical pixel dimensions.
- **`GpuContext::submit_frame`**: Executes Pass 1 (offscreen 2D or 3D scene into `ViewportTarget`) and Pass 2 (native `egui` editor UI onto the swapchain) in a single command submission per frame.

---

## 2. 2D Rendering Pipeline (`rustforge-renderer-2d`)

- **Shader:** `assets/shaders/sprite_2d.wgsl`
- **Features:**
  - Orthographic `Camera2D` with zoom, pan, and optional pixel-perfect snapping (`P`).
  - `SpriteBatcher` sorting queued sprites by `(sorting_layer, z_order, texture_handle)` and coalescing consecutive same-texture quads into minimal GPU draw calls.
  - Premultiplied-friendly alpha blending (`ALPHA_BLENDING`), per-sprite RGBA tint, UV sub-rects (`SpriteSheet`), flip X/Y, and custom pivots.
  - `Tilemap2D` multi-layer batched rendering and `ParticleEmitter2D` particle bursts.
  - Dynamic 2D ambient + up to 8 radial `PointLight2D` lights (`L` toggle).

---

## 3. 3D Rendering Pipeline (`rustforge-renderer-3d`)

- **Shaders:** `assets/shaders/shadow_3d.wgsl` (directional depth-only shadow pass), `assets/shaders/mesh_3d.wgsl` (Cook-Torrance microfacet PBR + 3×3 hardware PCF soft shadows), & `assets/shaders/skybox.wgsl` (procedural atmospheric gradient + sun disk).
- **Features:**
  - `Camera3D` supporting Perspective & Orthographic projection (`O`), orbit, ground pan, and zoom.
  - `Depth32Float` depth testing, CCW back-face culling, and **2048×2048 `Depth32Float` Directional Shadow Map** (`Renderer3D::render_shadow_pass`, normal-offset + slope bias, 3×3 hardware comparison PCF filtering, live `Shadows` toggle in 3D Viewport & `Window` menu).
  - Procedural primitives (`Cube`, `Sphere`, `Plane`, `Cylinder`, `Capsule`) plus imported glTF/GLB meshes (`MeshData::from_imported_mesh`).
  - `Material3D` PBR parameters (`base_color`, `roughness`, `metallic`, `ambient_strength`, optional `Texture3DHandle` albedo map) with in-place `Renderer3D::update_material()` to eliminate GPU slot leaks during live Inspector editing.
  - Multi-light evaluation: Directional Light (shadowed) + Point Light + Spot Light + hemisphere environment fill.
  - Dynamic-offset object uniform buffer (`min_uniform_buffer_offset_alignment`) and live resource counters (`mesh_count`, `material_count`, `texture_count`).

---

## 4. Verified Hardware Performance (`v1.0.0`, NVIDIA GeForce RTX 3050 Vulkan)

- **3D Visual Editor (`1600x900` + `egui` + PBR + Skybox):** `256.8 FPS` (`6.88 ms/frame`, 9 meshes / 4,994 tris).
- **2D Visual Editor (`1600x900` + `egui` + Tilemap + 2D Lighting):** `149.4 FPS` (`9.09 ms/frame`, 45 sprites in 4 draw calls).
- **Standalone Exported Game (`default_project.exe`, zero `egui`):** `1011.4 FPS` (`< 1.0 ms/frame`).
