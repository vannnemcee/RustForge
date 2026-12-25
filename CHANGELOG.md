# CHANGELOG.md — Version History

All notable changes to **RustForge Engine** will be documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and Semantic Versioning.

---

## [Unreleased]

### Planned
- Milestone 15: Build and Export (standalone Windows `.exe` runtime player, asset/scene packaging pipeline, editor Build & Export dialog with logs & error reporting, and verified standalone export test).

---

## [0.14.0-alpha] — 2026-12-25 (Milestone 14 — Project Management)

### Added
- Implemented `rustforge-project` (`ProjectManifest` `rustforge.ron` schema v1, `ProjectSettings`, `BuildSettings`, `TargetPlatform`, `Project`, `ProjectSummary`, `ProjectManager` create/open/discover/save and multi-scene registration).
- Added native editor Project Management UI (`crates/rustforge-editor/src/ui/project_modals.rs`): **New Project**, **Open Project**, **Save Project**, and **Project Settings & Scenes** modals (live settings/build editing, scene creation, scene switching, and startup scene configuration).
- Auto-bootstrapped `projects/default_project/rustforge.ron` on startup and routed `F5` Save / `F9` Reload through the active project.

---

## [0.13.0-alpha] — 2026-12-25 (Milestone 13 — Game Runtime)

### Added
- Implemented `rustforge-runtime` (`GameRuntime`, `RuntimeState`, `RuntimeInput`, `RuntimeStepReport`, `RuntimeError`) with isolated Play, Pause, Resume, and Stop lifecycle, independent Rapier2D/Rapier3D physics stepping, gameplay input routing, 2D/3D animation ticking, and guaranteed restoration of the untouched pre-Play editor scene upon Stop.
- Integrated `GameRuntime` into `rustforge-editor` with `Play (F6)` / `Resume` / `Pause` / `Stop` toolbar controls, `AudioSourceComponent::play_on_start` triggering, emerald/amber Play/Paused Scene Viewport status border & banner, and strict separation between runtime mutations and editor scene state.

---

## [0.12.0-alpha] — 2026-12-25 (Milestone 12 — Audio and Animation)

### Added
- Added `kira 0.10.8` (`cpal`, `wav`, `ogg`, `mp3`, `flac`) workspace dependency and implemented `rustforge-audio` (`AudioEngine`, clip caching, master volume/mute, pause/resume/stop, `AudioSourceComponent`, and pure-Rust PCM16 WAV SFX synthesizer creating `assets/audio/jump.wav`, `bounce.wav`, `chime.wav`).
- Extended `rustforge-animation` (`SpriteAnimator` & `SkeletalAnimator`) with clip listing, live parameter editing, resume, and frame/timeline scrubbing helpers.
- Wired live Kira SFX playback (2D Slime Jump, 3D Sphere Bounce, Scene Save), Toolbar master audio mute & volume slider, Asset Browser `Audio` filter & preview player, and Inspector sections for **2D Sprite Animation**, **3D Skeletal Animation**, and **Audio Source (Kira)** into `rustforge-editor`.

---

## [0.11.0-alpha] — 2026-12-25 (Milestone 11 — Asset Pipeline)

### Added
- Implemented `crates/rustforge-assets/src/manager.rs`: deterministic 64-bit FNV-1a `AssetId`, `AssetKind`, serializable `AssetRef`, `AssetMetadata`, `AssetCacheStats`, and `AssetManager` (recursive directory scanning, deduplicated `Arc<ImageData>` / `Arc<ModelData>` caching, hit/miss stats, invalidation, and validate-before-copy `import_file()`).
- Added two-tier GPU asset caching (`gpu_textures_2d` & `gpu_models_3d` keyed by `AssetId`) in `rustforge-editor` so repeated spawns share GPU buffers and textures.
- Upgraded Asset Browser in `crates/rustforge-editor/src/ui/bottom_panels.rs` with Grid Thumbnail View (`egui::TextureHandle` image thumbnails), List View toggle, live **Asset Preview & Metadata Pane** (texture preview + resolution, rotating 3D wireframe turntable preview + mesh/vertex/triangle/material stats, scene/shader previews), live cache stats & `Clear Cache`, and **`+ Import` Asset Modal** (`File -> Import Asset...`).

---

## [0.10.0-alpha] — 2026-12-25 (Milestone 10 — Editor Interactions)

### Added
- Added bounded 64-step `UndoHistory` (`crates/rustforge-editor/src/history.rs`) powered by `SceneDocument` snapshots with full Toolbar/Menu `Undo` & `Redo` controls and `Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z` shortcuts.
- Added `crates/rustforge-editor/src/ui/gizmo.rs` implementing:
  - Direct 3D raycast picking (Perspective & Orthographic) and 2D world-space sorted sprite picking on left-click in the Scene Viewport.
  - Interactive **Move**, **Rotate**, and **Scale** transform gizmos in both 2D and 3D workspaces with hover highlights, Grid Snap (`X`, configurable 3D/2D steps + 15° rotation snap), parent-space transform support, and live Rapier2D/Rapier3D body sync.
  - Toggleable (`G`) 3D floor grid (`Y = 0` + X/Z origin axes), top-right 3D XYZ orientation triad widget, adaptive 2D world grid, and 2D sprite selection outline.
- Added **Asset Browser → Scene Viewport drag-and-drop** (spawns `.glb`/`.gltf` at the cursor's 3D floor hit, spawns `.png`/`.jpg` as 2D sprites at cursor world position, or loads `.ron` scenes).
- Added **Hierarchy drag-and-drop reparenting** (drag onto any entity to reparent cycle-safely, or onto the top root drop zone to unparent).
- Added Middle-mouse drag camera pan in both 2D and 3D viewports, plus `1`/`2`/`3`, `G`, `X`, `Ctrl+D`, and `Delete` shortcuts.

---

## [0.9.0-alpha] — 2026-12-25 (Milestone 9 — Visual Editor)

### Added
- Added `egui 0.31`, `egui-wgpu 0.31`, and `egui-winit 0.31` workspace dependencies aligned with `wgpu 24` and `winit 0.30`.
- Added thread-safe `ConsoleLogLayer` & log ring buffer (`ConsoleLogEntry`, `ConsoleLogLevel`, `console_logs`, `clear_console_logs`) in `rustforge-core` for live editor console streaming.
- Added `ViewportTarget` and `GpuContext::submit_frame` multi-pass rendering support in `rustforge-renderer`.
- Built the complete dark-themed native visual desktop editor in `crates/rustforge-editor/src/ui/`:
  - Main Menu Bar (`File`, `Edit`, `Project`, `GameObject`, `Component`, `Window`, `Help` + Controls & About modals) and Toolbar (`Save`, `Move`/`Rotate`/`Scale`, `Play`/`Pause`/`Stop`, Physics Impulse, `2D`/`3D` Workspace switcher).
  - Resizable Hierarchy Panel (parent-child tree, search, add, select, active toggle, inline rename, duplicate, unparent, delete).
  - Resizable Inspector Panel (live Transform Position/Rotation/Scale editing, `SpriteComponent2D`, `MeshComponent3D`, `LightComponent`, `CameraComponent`, add/remove component, immediate GPU sync).
  - Central Live Scene Viewport embedding the offscreen 2D/3D texture with automatic resize, **Live On-Screen FPS & Render Stats Overlay**, quick toggles, and viewport-scoped camera controls.
  - Resizable Bottom Dock with Asset Browser (`assets/` & `projects/` browsing, search/type filter, Spawn `.glb`, Load `.ron`) and Live Console Panel, plus Status Bar.

---

## [0.8.0-alpha] — 2026-12-25 (Milestone 8 — 3D Systems)

### Added
- Added `rapier3d 0.22.0` and `gltf 1.4.1` workspace dependencies.
- Implemented glTF/GLB 3D model, mesh, PBR material, and embedded/external texture importing (`ModelData`, `ImportedMesh`, `ImportedMaterial`) in `rustforge-assets`, including built-in sample `assets/models/pyramid.glb`.
- Upgraded `rustforge-renderer-3d` and `assets/shaders/mesh_3d.wgsl` to Cook-Torrance microfacet PBR with `Texture3D` albedo texture mapping, hemisphere environment fill, Directional + Point + Spot lights, and a new procedural atmospheric `assets/shaders/skybox.wgsl` pass.
- Implemented `rustforge-physics-3d` powered by Rapier3D (`RigidBody3D`, `Collider3D` box/sphere/capsule, `CollisionEvent3D`, `RaycastHit3D`, `PhysicsWorld3D` with ECS `Transform` sync).
- Implemented 3D skeletal animation foundation (`Joint`, `Skeleton`, `Keyframe`, `TransformChannel`, `AnimationClip3D`, `SkeletalAnimator`) in `rustforge-animation`.
- Integrated live Skybox (`B` toggle), PBR texture-mapped Cube, imported `pyramid.glb` model, sweeping Spot Light, and bouncing Rapier3D `Physics 3D Sphere` (`Space` to bounce) into `rustforge-editor`'s 3D Workspace.

---

## [0.7.0-alpha] — 2026-12-25 (Milestone 7 — 2D Systems)

### Added
- Added `rapier2d 0.22.0` workspace dependency and configured compact `[profile.dev]` settings (`debug = "line-tables-only"`, external crates `debug = false`, `opt-level = 1`).
- Implemented layered `Tilemap2D` (`TileLayer`, `TileCell`, paint/erase, grid snapping, solid collider AABB extraction, batched rendering, RON/JSON persistence) in `rustforge-renderer-2d`.
- Implemented 2D sprite frame animation (`PlaybackState`, `SpriteAnimationClip`, `SpriteAnimator`) in `rustforge-animation`.
- Implemented `rustforge-physics-2d` on Rapier2D (`RigidBody2D`, `Collider2D` box/circle, `CollisionEvent2D`, `RaycastHit2D`, `PhysicsWorld2D` with `pixels_per_meter` scaling and ECS transform sync).
- Added dynamic 2D ambient + up to 8 radial `PointLight2D`s to `assets/shaders/sprite_2d.wgsl` and `Renderer2D`, plus `ParticleEmitter2D` with continuous/burst emission and alpha fade-out.
- Integrated all Milestone 7 2D systems live into `rustforge-editor`'s 2D Workspace (40-tile level, 38 Rapier2D bodies, jumping Physics Slime on `Space`, animated relic, 2D dynamic lighting toggle `L`, and particle bursts).

---

## [0.6.0-alpha] — 2026-12-25 (Milestone 6 — Scene and ECS)

### Added
- Added `serde 1` (`derive`), `ron 0.10`, `serde_json 1`, and enabled `glam/serde` across `rustforge-core` (`WorkspaceMode`, `Transform`, `Color`, `Rect`).
- Implemented parent-child transform hierarchy in `rustforge-scene`: `Parent`, `Children`, `GlobalTransform`, cycle-safe `set_parent`, `remove_parent`, `root_entities`, `despawn_recursive`, and top-down `propagate_transforms`.
- Added serializable 2D/3D scene descriptors (`SpriteComponent2D`, `MeshComponent3D`, `Primitive3D`, `CameraComponent`, `LightComponent`, `LightKind`), `Scene`, and `GameObjectKind` object presets.
- Implemented versioned `SceneDocument` (`SCENE_FORMAT_VERSION = 1`) with RON and JSON string & file save/load (`save_to_file`, `load_from_file`).
- Upgraded `rustforge-editor` to manage an active `Scene` with `GlobalTransform` propagation (adding an orbiting child `Satellite Moon` parented to `Cyan Sphere`) plus live Save (`F5`) and Load (`F9`) to `projects/default_scene.ron` with automatic GPU rehydration.

---

## [0.5.0-alpha] — 2026-12-25 (Milestone 5 — 3D Renderer)

### Added
- Added `GpuContext::DEPTH_FORMAT`, `create_depth_texture()`, and `render_frame_with_depth()` in `rustforge-renderer`.
- Created `assets/shaders/mesh_3d.wgsl` implementing world-normal lighting (hemisphere ambient fill, directional key light, attenuated point light, Blinn-Phong specular scaled by `roughness`/`metallic`, and subtle Fresnel rim).
- Implemented `rustforge-renderer-3d`: `Camera3D` & `Projection3D` (perspective/orthographic orbit camera), `MeshVertex` & `MeshData` with 5 outward-CCW procedural primitives (`cube`, `checkered_plane`, `uv_sphere`, `cylinder`, `capsule`), `GpuMesh`, `Material3D`, `MeshRenderer3D`, `DirectionalLight`/`PointLight`/`SpotLight`/`SceneLighting`, and `Renderer3D` (depth testing, back-face culling, dynamic-offset per-object uniforms).
- Integrated live 3D studio scene (6 ECS mesh entities, orbiting point light, interactive orbit/pan/zoom/projection camera controls) alongside the 2D Renderer (`F2` switches cleanly between 3D and 2D workspaces) in `rustforge-editor`.

---

## [0.4.0-alpha] — 2026-12-25 (Milestone 4 — 2D Renderer)

### Added
- Added `bytemuck 1` (`derive`) and `image 0.25` (`png`, `jpeg`) workspace dependencies.
- Implemented `rustforge-assets`: `ImageData` (PNG/JPG file & memory decoding, PNG saving, procedural checkerboard & built-in `64x64` pixel-art sprite sheet) and `SpriteSheet` (uniform grid & spaced UV rect slicing).
- Added `GpuContext::render_frame()` in `rustforge-renderer` for clean multi-pipeline render pass composition.
- Created `assets/shaders/sprite_2d.wgsl` and implemented `rustforge-renderer-2d`: `Camera2D` (orthographic, zoom, rotation, `screen_to_world`, pixel-perfect snapping), `Texture2D` (`Nearest`/`Linear`), `Sprite` (sorting layers, Z-order, UV slicing, tint, flip X/Y, pivot), `SpriteBatcher` (texture-coalesced batching), and `Renderer2D` (alpha blending & dynamic GPU buffers).
- Integrated live 2D sprite scene (`assets/sprites/default_sheet.png`, 7 ECS sprites batched into 3 draw calls) and interactive 2D camera controls (`WASD`/Arrows, Scroll/`=`/`-`, `P`, `R`, `F2`) in `rustforge-editor`.

---

## [0.3.0-alpha] — 2026-12-25 (Milestone 3 — Shared Engine Core)

### Added
- Added `glam 0.29` math dependency and re-exported `Vec2`, `Vec3`, `Vec4`, `Quat`, `Mat3`, `Mat4`, `UVec2`, `IVec2` from `rustforge-core`.
- Implemented core primitives in `rustforge-core`: `Transform`, `Color`, `Rect`, `Time` (variable delta, max-delta clamp, time scale, smoothed FPS, `60 Hz` fixed-step accumulator), `Handle<T>`, `ResourcePool<T>`, and `Resources`.
- Implemented backend-agnostic input subsystem in `rustforge-input`: `KeyCode`, `MouseButton`, `InputState`, `InputBinding`, and `ActionMap`.
- Implemented generational ECS foundation in `rustforge-scene`: `Entity`, `EntityAllocator`, `Component`, `World` (`spawn`, `despawn`, typed component storage, `query`, `query_mut`, `query_two`), and shared components (`Name`, `Tag`, `Active`).
- Integrated `input_bridge`, `Time`, `InputState`, `ActionMap`, `Resources`, and a bootstrap `World` into `rustforge-editor`'s live window loop.

---

## [0.2.0-alpha] — 2026-12-25 (Milestone 2 — Window and GPU)

### Added
- Added `winit 0.30`, `wgpu 24`, and `pollster 0.4` to workspace dependencies.
- Implemented `rustforge-renderer`: `GpuContext<'window>`, `ClearColor` (with `EDITOR_DARK_3D` and `EDITOR_DARK_2D` presets), and typed `RendererError`.
- Implemented `wgpu` swapchain surface setup (sRGB preference, VSync/Fifo, zero-size minimize guard, resize reconfiguration, and `Lost`/`Outdated` recovery) and clear-color render pass presentation.
- Upgraded `rustforge-editor` to host a native `winit 0.30` `ApplicationHandler` desktop window with keyboard controls (`F2` workspace clear-color toggle, `Esc` exit), resize handling, and `--max-frames <COUNT>` CLI smoke-test flag.
- Added `.cargo/config.toml` configuring `-C link-self-contained=yes` for `x86_64-pc-windows-gnu` compatibility with WinLibs MinGW-w64.

---

## [0.1.0-alpha] — 2026-12-25 (Milestone 1 — Project Foundation)

### Added
- Initialized Git repository and 14-crate Rust Cargo workspace (`edition = "2024"`, resolver `3`).
- Established workspace-wide lint policy (`unsafe_code = "deny"`, `missing_docs = "warn"`, Clippy `all`).
- Created project governance and tracking documentation: `README.md`, `RULES.md`, `POINT.md`, `ROADMAP.md`, `TODO.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `LICENSE`.
- Created initial architecture and system specification documents under `docs/`.
- Created `rustforge-core` with engine metadata, `EngineConfig`, `LogLevel`, typed `CoreError`, and structured logging initialization (`tracing` + `tracing-subscriber`).
- Initialized modular crate boundaries for `rustforge-renderer`, `rustforge-renderer-2d`, `rustforge-renderer-3d`, `rustforge-physics-2d`, `rustforge-physics-3d`, `rustforge-scene`, `rustforge-assets`, `rustforge-animation`, `rustforge-audio`, `rustforge-input`, `rustforge-runtime`, `rustforge-project`, and `rustforge-editor`.
- Created runnable `rustforge` application entry point in `rustforge-editor` with CLI argument handling (`--help`, `--version`, `--log-level`) and startup/shutdown diagnostics.
