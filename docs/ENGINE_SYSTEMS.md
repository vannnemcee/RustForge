# RustForge Engine — Core Engine Systems (`v1.0.0`)

This document tracks the implemented status of all 22 core engine systems across the 14-crate Cargo workspace.

| # | System | Primary Crate(s) | Status | Verified Highlights |
| :---: | :--- | :--- | :--- | :--- |
| 1 | Entity Component System (ECS) | `rustforge-scene` | **Implemented (v1.0.0)** | Generational `Entity`, type-erased `World`, `query`, `query_two`, `Name`, `Tag`, `Active`. |
| 2 | Scene Management | `rustforge-scene` | **Implemented (v1.0.0)** | `Scene`, `GameObjectKind` 2D/3D presets, multi-scene switching. |
| 3 | Transform System | `rustforge-core`, `rustforge-scene` | **Implemented (v1.0.0)** | `Transform`, `Parent`/`Children`, cycle-safe reparenting, top-down `GlobalTransform`. |
| 4 | 2D Rendering Pipeline | `rustforge-renderer-2d` | **Implemented (v1.0.0)** | `Camera2D`, `Texture2D`, `Sprite`, alpha blending, sorting layers/Z-order, `SpriteBatcher`, `sprite_2d.wgsl`. |
| 5 | 3D Rendering Pipeline | `rustforge-renderer-3d` | **Implemented (v1.0.0)** | `Camera3D`, `Depth32Float`, back-face culling, 5 primitives, dynamic uniform offsets, `mesh_3d.wgsl`. |
| 6 | Camera System | `rustforge-renderer-2d`, `rustforge-renderer-3d` | **Implemented (v1.0.0)** | 2D ortho + pixel-perfect; 3D perspective/ortho orbit, pan, zoom. |
| 7 | Lighting System | `rustforge-renderer-2d`, `rustforge-renderer-3d` | **Implemented (v1.0.0)** | 2D ambient + 8 point lights; 3D Directional, Point, Spot, hemisphere env + procedural `skybox.wgsl`. |
| 8 | Material System | `rustforge-renderer-3d` | **Implemented (v1.0.0)** | Cook-Torrance PBR (`base_color`, `roughness`, `metallic`, `albedo_texture`) + in-place `update_material`. |
| 9 | Texture Management | `rustforge-assets`, `rustforge-renderer-2d/3d` | **Implemented (v1.0.0)** | PNG/JPG decoding, `Texture2D`, `Texture3D`, GPU handle caching keyed by `AssetId`. |
| 10 | Asset Management | `rustforge-assets` | **Implemented (v1.0.0)** | Deterministic FNV-1a `AssetId`, `AssetRef`, `AssetMetadata`, `AssetManager` cache + `import_file`. |
| 11 | Model Importing | `rustforge-assets` | **Implemented (v1.0.0)** | glTF / GLB (`gltf 1.4`) mesh, normal, UV, PBR material, and embedded/external texture importer. |
| 12 | Sprite Management | `rustforge-assets`, `rustforge-renderer-2d` | **Implemented (v1.0.0)** | `SpriteSheet` UV grid slicing + `Tilemap2D` multi-layer tile editing & solid colliders. |
| 13 | Animation System | `rustforge-animation` | **Implemented (v1.0.0)** | 2D `SpriteAnimator` clips/state/scrubbing; 3D `Skeleton`, `AnimationClip3D`, `SkeletalAnimator`. |
| 14 | Physics System | `rustforge-physics-2d`, `rustforge-physics-3d` | **Implemented (v1.0.0)** | Rapier2D & Rapier3D (`0.22`) static/dynamic/kinematic rigid bodies, gravity, ECS `Transform` sync. |
| 15 | Collision System | `rustforge-physics-2d`, `rustforge-physics-3d` | **Implemented (v1.0.0)** | 2D box/circle & 3D box/sphere/capsule colliders, collision events, and 2D/3D raycasting. |
| 16 | Audio System | `rustforge-audio` | **Implemented (v1.0.0)** | Kira (`0.10.8`) CPAL audio engine, `.wav`/`.ogg`/`.mp3`/`.flac` caching, volume/mute, WAV SFX synth. |
| 17 | Input System | `rustforge-input` | **Implemented (v1.0.0)** | Backend-agnostic `InputState` (keyboard/mouse/scroll/axis) and `ActionMap` bindings. |
| 18 | Particle System | `rustforge-renderer-2d` | **Implemented (v1.0.0)** | `ParticleEmitter2D` continuous & burst emission with velocity, gravity, and alpha fade. |
| 19 | Scene Serialization | `rustforge-scene` | **Implemented (v1.0.0)** | Versioned `SceneDocument` (`v1`) round-tripping through RON and JSON. |
| 20 | Project Management | `rustforge-project` | **Implemented (v1.0.0)** | Versioned `rustforge.ron` manifest, `ProjectSettings`, `BuildSettings`, multi-scene & discovery. |
| 21 | Game Runtime | `rustforge-runtime` | **Implemented (v1.0.0)** | Isolated `GameRuntime` Play/Pause/Resume/Stop + standalone `rustforge-player` binary. |
| 22 | Build & Export System | `rustforge-project` | **Implemented (v1.0.0)** | `ExportPipeline` verified Windows x64 standalone packaging, structured logs, and CLI `--export`. |
| — | Diagnostics & Profiling | `rustforge-core`, `rustforge-editor` | **Implemented (v1.0.0)** | `Time`, `ConsoleLogLayer`, 120-frame `FrameProfiler` (Avg & 1% Low FPS, Update/UI/Render breakdown). |
