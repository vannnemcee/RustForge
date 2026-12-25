# RustForge Engine

**RustForge Engine** is a custom, modular 2D & 3D game engine and native desktop visual editor built with Rust.

Designed around first-class 2D and 3D workflows, RustForge separates its core systems, rendering pipelines, physics worlds, scene/ECS layer, runtime, and native visual editor into a clean Cargo workspace.

> **Current Development Status:** **v1.0.0 — All 16 Milestones Completed & Verified!**
> All 14 modular crates are active, verified with **94 passing unit & cross-crate integration tests** (0 warnings, `unsafe_code = "deny"`), and hardware-verified on Vulkan (RTX 3050) + Kira CPAL audio — including a standalone exported Windows `.exe` (`rustforge-player`) running at **`1011.4 FPS`**.

---

## Implemented Features (Verified)

- Modular 14-crate Cargo workspace architecture (`edition = "2024"`).
- Core engine metadata, configuration, and structured error types (`rustforge-core`).
- Structured logging subsystem powered by `tracing` and `tracing-subscriber` with `RUST_LOG` environment filter support and log-level configuration.
- Application entry point binary (`rustforge` in `rustforge-editor`) with CLI argument parsing (`--version`, `--help`, `--log-level`, `--mode`, `--max-frames`), native desktop window (`winit 0.30`), and clean shutdown lifecycle.
- Shared `wgpu 24` GPU rendering context (`rustforge-renderer::GpuContext`) with adapter/device initialization, swapchain resize handling, minimize safety, surface recovery, and clear-color frame presentation (`F2` toggles 2D/3D clear-color presets, `Esc` closes).
- Shared Engine Core (`rustforge-core`, `rustforge-input`, `rustforge-scene`): `glam 0.29` math, `Transform`/`Color`/`Rect`, `Time` (delta time, smoothed FPS, 60 Hz fixed timestep), generational `Handle<T>`/`ResourcePool<T>` & `Resources`, backend-agnostic keyboard/mouse `InputState` + `ActionMap`, and generational ECS `World`.
- 2D Rendering Pipeline (`rustforge-assets`, `rustforge-renderer-2d`): PNG/JPG texture loading, `SpriteSheet` UV slicing, `Camera2D` (orthographic + pixel-perfect mode), `Texture2D`, alpha-blended `Sprite` rendering, sorting layers/Z-order, and texture-coalesced `SpriteBatcher` (`assets/shaders/sprite_2d.wgsl`).
- 3D Rendering Pipeline (`rustforge-renderer-3d`): Procedural 3D meshes (`Cube`, `Plane`, `Sphere`, `Cylinder`, `Capsule`), `Depth32Float` depth testing, back-face culling, `Camera3D` (perspective & orthographic orbit/pan/zoom), directional & point lighting, `Material3D` foundation, and dynamic-offset uniform `Renderer3D` (`assets/shaders/mesh_3d.wgsl`).
- Scene & Hierarchy Management (`rustforge-scene`): Cycle-safe parent-child `GlobalTransform` propagation, `GameObjectKind` 2D/3D presets, recursive despawn, and versioned RON/JSON scene saving & loading (`F5` Save / `F9` Load with live GPU rehydration).
- 2D Game Systems (`rustforge-renderer-2d`, `rustforge-animation`, `rustforge-physics-2d`): Multi-layer `Tilemap2D` (paint/erase/snap/colliders/RON+JSON), `SpriteAnimator` frame state machine, **Rapier2D** rigid bodies/box+circle colliders/collision events/raycasting, dynamic 2D point lighting in WGSL, and `ParticleEmitter2D`.
- 3D Game Systems (`rustforge-assets`, `rustforge-renderer-3d`, `rustforge-physics-3d`, `rustforge-animation`): glTF/GLB importing (`gltf 1.4`), Cook-Torrance PBR + albedo texture mapping + Directional/Point/Spot lighting + atmospheric `skybox.wgsl`, **Rapier3D** rigid bodies/box+sphere+capsule colliders/raycasting, and 3D skeletal animation (`Skeleton`, `AnimationClip3D`, `SkeletalAnimator`).
- Native Desktop Visual Editor & Interactions (`rustforge-editor::ui`, `rustforge-editor::history`, `rustforge-renderer::ViewportTarget`, `rustforge-core::logging`): Dark-themed `egui 0.31` interface with Main Menu Bar, Toolbar (`Save`, `Undo`/`Redo`, `Move`/`Rotate`/`Scale`, `Play`/`Pause`/`Stop`, `2D`/`3D` switcher), embedded offscreen Scene Viewport with live FPS overlay, 2D/3D grids & XYZ orientation triad, direct 2D/3D object picking, interactive Move/Rotate/Scale gizmos with Grid Snap, Hierarchy (with drag-and-drop reparenting), Inspector (live Transform & Component editing), Asset Browser (thumbnail grid, live 2D/3D preview pane, importer modal, drag-and-drop placement), and live `tracing` Console Panel.
- Asset Pipeline (`rustforge-assets::manager`): Deterministic `AssetId`, `AssetRef`, `AssetMetadata`, centralized `AssetManager` with deduplicated CPU & GPU texture/model caching, hit/miss telemetry, and validate-before-copy external asset importing.
- Audio & Animation (`rustforge-audio`, `rustforge-animation`): Kira (`0.10.8`) hardware audio playback (`.wav`/`.ogg`/`.mp3`/`.flac`), master volume/mute, built-in WAV SFX (`jump.wav`, `bounce.wav`, `chime.wav`), `AudioSourceComponent`, and live Inspector controls + scrubbing for 2D `SpriteAnimator` and 3D `SkeletalAnimator`.
- Isolated Game Runtime (`rustforge-runtime`): Dedicated `GameRuntime` session cloning the active scene into isolated runtime ECS + Rapier2D/Rapier3D physics worlds for true Play / Pause / Resume / Stop execution (`F6`) without mutating the original editing scene.
- Project Management (`rustforge-project`): Versioned `rustforge.ron` manifests, project & build settings, multi-scene registration, project discovery, and native editor modals for creating, opening, saving, and configuring projects and scenes.
- Build & Export Pipeline (`rustforge-project::export`, `rustforge-player`): Verified standalone Windows x64 `.exe` export packaging the standalone game runtime, project manifest, scenes, and assets from the editor (`Build & Export Game...`) or CLI (`--export <DIR>`).
- Built-In Performance Profiler & Optimization (`rustforge-core::profiler`, `rustforge-editor::ui::profiler`): 120-frame sparkline graph, Avg & 1% Low FPS, per-subsystem timing bars (**Update/Physics**, **Editor UI**, **GPU Render**), live GPU/Asset/Audio/Undo resource telemetry, zero-leak in-place 3D material updates, optimized LTO/stripped release profile, and full cross-crate integration test coverage.
- Complete project documentation and persistent AI/contributor memory system (`POINT.md`, `RULES.md`, `ROADMAP.md`, `TODO.md`, `CHANGELOG.md`, `docs/`).

## Post-1.0 Future Extensions

- Verified Linux & macOS standalone export targets.
- 3D animation state-machine blending and retargeting.
- Cascaded shadow maps and post-processing pipeline.
- Hot-reloading shaders and scripting/plugin APIs.

---

## Technology Stack

| Layer | Planned / Active Choice | Status |
| :--- | :--- | :--- |
| Language & Workspace | Rust (Edition 2024), Cargo Workspace | **Active** |
| Logging & Diagnostics | `tracing`, `tracing-subscriber` | **Active** |
| Error Handling | `thiserror` | **Active** |
| Windowing & GPU | `winit` (`0.30`), `wgpu` (`24`), `pollster` (`0.4`), WGSL | **Active** (Milestone 2) |
| Mathematics | `glam` (`0.29`) | **Active** (Milestone 3) |
| Serialization | `serde` (`1`), `ron` (`0.10`), `serde_json` (`1`) | **Active** (Milestone 6) |
| 2D & 3D Physics | `rapier2d` (`0.22`), `rapier3d` (`0.22`) | **Active** (Milestones 7 & 8) |
| Asset Importing | `image` (`0.25`, PNG/JPG), `gltf` (`1.4`, glTF/GLB) | **Active** (Milestones 4 & 8) |
| Native Editor UI | `egui` (`0.31`), `egui-wgpu` (`0.31`), `egui-winit` (`0.31`) | **Active** (Milestone 9) |
| Audio | `kira` (`0.10`, CPAL + WAV/OGG/MP3/FLAC) | **Active** (Milestone 12) |

---

## Prerequisites & Installation

- **Rust Toolchain:** Rust `1.85+` (verified on `rustc 1.100.1` / `cargo 1.100.1`).
- **Platform:** Windows (primary development environment), with cross-platform design targeting Linux as well.

Install Rust via [rustup](https://rustup.rs/) if not already installed.

---

## Build & Run Instructions

```powershell
# Type-check all crates in the workspace
cargo check --workspace

# Run all unit and integration tests
cargo test --workspace

# Build the workspace
cargo build --workspace

# Run the RustForge Visual Editor (3D Workspace default)
cargo run -p rustforge-editor

# Run directly in 2D Workspace
cargo run -p rustforge-editor -- --mode 2d

# Export a standalone Windows desktop game bundle from CLI
cargo run -p rustforge-editor -- --export projects/default_project

# Display version or CLI help
cargo run -p rustforge-editor -- --version
cargo run -p rustforge-editor -- --help
```

---

## Workspace Layout

```text
RustForge/
├── Cargo.toml                  # Workspace manifest & shared lints/dependencies
├── POINT.md                    # Persistent development memory
├── RULES.md                    # Mandatory engineering & architecture rules
├── ROADMAP.md                  # 16-milestone development plan
├── TODO.md                     # Active prioritized task checklist
├── CHANGELOG.md                # Version history
├── docs/                       # Architecture & system design documentation
├── crates/
│   ├── rustforge-core/         # Core config, logging, errors, shared engine primitives
│   ├── rustforge-renderer/     # Shared GPU device, surface, and render context
│   ├── rustforge-renderer-2d/  # 2D sprite, tilemap, and 2D lighting pipeline
│   ├── rustforge-renderer-3d/  # 3D mesh, PBR material, and 3D lighting pipeline
│   ├── rustforge-physics-2d/   # Rapier2D physics integration
│   ├── rustforge-physics-3d/   # Rapier3D physics integration
│   ├── rustforge-scene/        # ECS, transform hierarchy, scene serialization
│   ├── rustforge-assets/       # Asset registry, loaders, and caching
│   ├── rustforge-animation/    # 2D sprite & 3D skeletal animation
│   ├── rustforge-audio/        # Audio playback and management
│   ├── rustforge-input/        # Keyboard, mouse, and action mapping
│   ├── rustforge-runtime/      # Isolated game play-mode & standalone runtime
│   ├── rustforge-project/      # Project settings, scene registry, build/export config
│   └── rustforge-editor/       # Native desktop visual editor & main binary entry point
├── assets/                     # Built-in engine assets & shaders
├── projects/                   # Sample / user projects directory
├── examples/                   # Standalone example projects
├── tests/                      # Workspace-level integration tests
└── tools/                      # Developer & build utilities
```

---

## License

Licensed under the MIT License. See [LICENSE](LICENSE) for details.
