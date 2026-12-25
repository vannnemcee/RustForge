# RustForge Engine — Rendering Architecture

> **Status:** Milestones 2, 4 & 5 Implemented (`rustforge-renderer`, `rustforge-renderer-2d`, `rustforge-renderer-3d`); Advanced 2D/3D Features Planned (Milestones 7 & 8)
> **Last Updated:** 2026-12-25

---

## 1. Implemented Rendering Layers

### 1.1 Shared GPU Layer (`rustforge-renderer` — Milestones 2 & 5)
- Initializes `wgpu 24` with `Backends::PRIMARY` (Vulkan / DirectX 12 / Metal) and high-performance adapter preference.
- Uses `Arc<Window>` owned surface targets (`GpuContext<'static>`) with zero `unsafe` code (`unsafe_code = "deny"`).
- Prefers sRGB swapchain formats (`Bgra8UnormSrgb` / `Rgba8UnormSrgb`) and VSync (`AutoVsync` / `Fifo`).
- Safely ignores `0x0` resize events and recovers from `SurfaceError::Lost | Outdated`.
- Provides `render_clear_frame()`, `render_frame(|pass| ...)`, `render_frame_with_depth(depth_view, |pass| ...)`, and `create_depth_texture()` (`Depth32Float`).

### 1.2 Dedicated 2D Pipeline (`rustforge-renderer-2d` — Milestone 4)
- **Shader (`assets/shaders/sprite_2d.wgsl`):** `@group(0)` camera uniform (`view_proj`), `@group(1)` sprite texture + sampler, vertex positions/UVs/RGBA tint, alpha discard + `wgpu::BlendState::ALPHA_BLENDING`.
- **Camera (`Camera2D`):** Right-handed orthographic projection (`+X` right, `+Y` up), zoom, roll, `screen_to_world()`, and `pixel_perfect` snapping.
- **Textures & Batching (`Texture2D`, `Sprite`, `SpriteBatcher`, `Renderer2D`):** Sorting by `(sorting_layer, z_order, texture)` with automatic texture-coalesced draw calls and auto-growing vertex/index buffers.

### 1.3 Dedicated 3D Pipeline (`rustforge-renderer-3d` — Milestone 5)
- **Shader (`assets/shaders/mesh_3d.wgsl`):** `@group(0)` camera (`view_proj`, `camera_pos`) + scene lighting (hemisphere ambient, directional key light, attenuated point light); `@group(1)` dynamic-offset per-object uniform (`model`, `normal_matrix`, `base_color`, `[roughness, metallic, ambient_strength]`).
- **Meshes (`MeshVertex`, `MeshData`, `GpuMesh`):** Indexed CCW triangle meshes with procedural `cube`, `checkered_plane`, `uv_sphere`, `cylinder`, and `capsule` generators.
- **Pipeline (`Renderer3D`):** `Depth32Float` depth testing (`CompareFunction::Less`, write enabled), `Face::Back` culling, automatic depth texture resize, and GPU-aligned dynamic uniform buffer (`min_uniform_buffer_offset_alignment`).
- **Camera & Materials (`Camera3D`, `Material3D`, `MeshRenderer3D`):** Supports both `Perspective` and `Orthographic` projections, orbit/pan/zoom navigation, and ECS-driven mesh rendering.

---

## 2. Planned Rendering Extensions

- **Milestone 7 (2D):** Tilemap chunk rendering, 2D dynamic lighting, and 2D particle emitters.
- **Milestone 8 (3D):** Texture-mapped PBR materials, glTF/GLB meshes, spot lights, basic shadow mapping, skybox, and environment lighting.
- **Milestone 9 (Editor):** Offscreen viewport render targets integrated with `egui-wgpu`.
