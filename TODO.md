# TODO.md — Task Management

Tasks are marked `[x]` **only after** implementation and verification (`cargo check`, `cargo test`, `cargo build`).

---

## Critical (Completed — Milestone 1: Project Foundation)

- [x] Inspect workspace and verify Rust toolchain (`rustc 1.100.1`).
- [x] Initialize Git repository and workspace directory layout.
- [x] Create root `Cargo.toml` workspace manifest, `.gitignore`, `LICENSE`, and `CONTRIBUTING.md`.
- [x] Write core documentation (`README.md`, `RULES.md`, `POINT.md`, `ROADMAP.md`, `TODO.md`, `CHANGELOG.md`).
- [x] Write initial technical documentation under `docs/`.
- [x] Implement `rustforge-core` (engine metadata, configuration, error types, `tracing` logging setup, and unit tests).
- [x] Initialize remaining 12 library workspace crates with clean module boundaries and metadata.
- [x] Implement `rustforge-editor` application entry point (`rustforge` binary) with CLI flags, logging initialization, and lifecycle reporting.
- [x] Run and verify `cargo check --workspace`.
- [x] Run and verify `cargo test --workspace` (27 passed, 0 failed).
- [x] Run and verify `cargo build --workspace` (0 errors, 0 warnings).
- [x] Run and verify `cargo run -p rustforge-editor` (default, `--version`, `--help`, `--log-level debug --mode 2d`, invalid flag).

---

## High Priority (Milestones 2–6 Complete)

- [x] **Milestone 2:** Integrate `winit` (`0.30`) window creation and `ApplicationHandler` event loop.
- [x] **Milestone 2:** Initialize `wgpu` (`24`) surface, device, queue, and clear-color render pass with resize and surface-recovery handling.
- [x] **Milestone 2:** Verify workspace build, unit tests (31 passed), and live hardware GPU rendering (3D & 2D clear-color presets).
- [x] **Milestone 3:** Implement shared math (`glam`), `Transform`/`Color`/`Rect`, `Time` clock (delta + 60 Hz fixed step), `Handle`/`ResourcePool`/`Resources`, `rustforge-input` (`InputState` + `ActionMap`), and `rustforge-scene` ECS `World`, integrated into `rustforge-editor` (47 tests passed).
- [x] **Milestone 4:** Implement `rustforge-assets` (`ImageData` PNG/JPG decoding + `SpriteSheet` UV slicing), `assets/shaders/sprite_2d.wgsl`, and `rustforge-renderer-2d` (`Camera2D` + pixel-perfect mode, `Texture2D`, `Sprite`, alpha blending, sorting layers/Z-order, `SpriteBatcher`, `Renderer2D`) wired into `rustforge-editor` (55 tests passed, verified live on Vulkan: 7 sprites batched into 3 draw calls).
- [x] **Milestone 5:** Implement `assets/shaders/mesh_3d.wgsl`, `GpuContext::render_frame_with_depth`, and `rustforge-renderer-3d` (`Camera3D` perspective/orthographic orbit, 5 procedural 3D meshes, `Depth32Float` depth testing, back-face culling, directional + point lighting, `Material3D`, `Renderer3D`) wired into `rustforge-editor` (58 tests passed, verified live on Vulkan: 6 meshes / 2384 triangles + 2D regression verified).
- [x] **Milestone 6:** Implement parent-child transform hierarchy (`Parent`, `Children`, `GlobalTransform`, cycle checks, `despawn_recursive`), `Scene` + `GameObjectKind` factory, and versioned RON/JSON save & load (`serde`, `ron`, `serde_json`), integrated with live GPU rehydration (`F5`/`F9`) in `rustforge-editor` (64 tests passed, verified live on Vulkan: 16 entities, 7 3D meshes / 4036 triangles + 7 2D sprites).

---

## Medium Priority (Milestones 7–15 Complete!)

- [x] **Milestone 7:** Implement 2D Tilemap (layers, paint/erase, grid snapping, solid tile colliders, RON/JSON save/load), `rustforge-animation` 2D Sprite Animation (`SpriteAnimator`, clips, looping, speed, state switching), `rustforge-physics-2d` Rapier2D physics (static/dynamic/kinematic bodies, box/circle colliders, gravity, collision events, raycasting), 2D dynamic point lighting in WGSL, and `ParticleEmitter2D`, all live in `rustforge-editor` (69 tests passed, verified live on Vulkan).
- [x] **Milestone 8:** Implement `rustforge-assets` glTF/GLB importer (`gltf 1.4.1`, `ModelData`, `assets/models/pyramid.glb`), Cook-Torrance PBR + `Texture3D` albedo mapping + `SpotLight` + procedural `skybox.wgsl` in `rustforge-renderer-3d`, `rustforge-physics-3d` Rapier3D physics (static/dynamic/kinematic, box/sphere/capsule colliders, gravity, collisions, 3D raycasting), and 3D skeletal animation (`Skeleton`, `AnimationClip3D`, `SkeletalAnimator`) in `rustforge-animation`, all live in `rustforge-editor` (71 tests passed, verified live on Vulkan).
- [x] **Milestone 9:** Build native `egui 0.31` (`egui-wgpu` + `egui-winit`) dark-mode Visual Editor with offscreen `ViewportTarget`, live FPS & render stats overlay, Main Menu Bar, Toolbar (`Save`, `Move`/`Rotate`/`Scale`, `Play`/`Pause`/`Stop`, `2D`/`3D` Workspace switcher), Hierarchy Panel, Inspector Panel (live Transform & Component editing with GPU sync), Asset Browser (folder nav, search, spawn `.glb`, load `.ron`), and live `tracing` Console Panel (75 tests passed, verified live on Vulkan in 3D & 2D).
- [x] **Milestone 10:** Implement direct 2D/3D viewport picking, interactive Move/Rotate/Scale gizmos with Grid Snap, 2D/3D grids & 3D XYZ orientation triad, 64-step `UndoHistory` (`Ctrl+Z`/`Ctrl+Y` + Toolbar/Menu buttons), Middle-mouse pan, Asset Browser → Viewport drag-and-drop (`.glb`/`.png`/`.ron`), and Hierarchy drag-and-drop reparenting (81 tests passed, verified live on Vulkan in 3D & 2D).
- [x] **Milestone 11:** Implement full Asset Pipeline: `AssetId`/`AssetKind`/`AssetRef`/`AssetMetadata`, centralized `AssetManager` with deduplicated CPU texture/model caching & validated `import_file()`, GPU texture/model handle caching in `rustforge-editor`, Asset Browser Grid thumbnail view (`egui::TextureHandle`), live 2D/3D Asset Preview pane (including rotating 3D model wireframe turntable), and Import Asset modal dialog (84 tests passed, verified live on Vulkan in 3D & 2D).
- [x] **Milestone 12:** Integrate Kira (`0.10.8`) audio engine in `rustforge-audio` (`AudioEngine`, clip caching, `.wav`/`.ogg`/`.mp3`/`.flac` playback, master volume/mute, `AudioSourceComponent`, built-in PCM WAV SFX synthesizer generating `jump.wav`/`bounce.wav`/`chime.wav`) and live 2D `SpriteAnimator` + 3D `SkeletalAnimator` Inspector playback/scrubbing controls & Asset Browser audio previews (85 tests passed, verified live on Vulkan + CPAL audio).
- [x] **Milestone 13:** Implement isolated `rustforge-runtime` (`GameRuntime`, `RuntimeState`, `RuntimeInput`, `RuntimeStepReport`) with full Play/Pause/Resume/Stop isolation (clones editor `SceneDocument` into independent runtime scene & Rapier2D/Rapier3D physics worlds, preserving untouched original editor scene on Stop), integrated with `F6` shortcut, `Resume` button, and Play/Paused viewport banner in `rustforge-editor` (85 tests passed, verified live on Vulkan + CPAL).
- [x] **Milestone 14:** Implement `rustforge-project` (`ProjectManifest` `rustforge.ron` schema v1, `ProjectSettings`, `BuildSettings`, `TargetPlatform`, `Project`, `ProjectManager` create/open/discover/save & multi-scene management) and native editor modals (`New Project`, `Open Project`, `Project Settings & Scenes`) with live auto-bootstrapped `projects/default_project/` (86 tests passed, all 14 crates active, verified live on Vulkan + CPAL).
- [x] **Milestone 15:** Implement standalone Windows game player (`rustforge-player` in `rustforge-runtime`, zero editor UI), `ExportPipeline` in `rustforge-project` (validation, binary build, manifest/scene/asset bundling, structured build logs, honest Linux rejection on Windows), native editor **Build & Export Game...** modal + `--export` CLI, and verified live execution of exported `default_project.exe` on Vulkan + Kira CPAL (`919.9 FPS`, 88 tests passed).

---

## Low Priority (Milestone 16 Complete — Post-1.0 Backlog)

- [x] **Milestone 16:** Implement built-in `FrameProfiler` & Performance Profiler UI window (120-frame sparkline, 1% low FPS, subsystem timings, GPU/Asset/Audio/Undo resource counters), fix 3D material & 2D texture leaks in `sync_entity_gpu`, configure `[profile.release]` LTO/strip, add cross-crate integration test suite covering all 14 crates (**94 passed, 0 failed**), audit documentation, and verify live 3D/2D/standalone export on Vulkan + Kira (`v1.0.0`).
- [ ] Add verified Linux standalone export target on a native Linux host.
- [ ] Design 3D animation state-machine blending and post-processing extensions.
