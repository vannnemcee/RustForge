# ROADMAP.md — RustForge Engine Development Roadmap

This document tracks the 16 sequential development milestones for **RustForge Engine**.
Milestones are completed strictly one at a time and marked complete only after compilation and verification.

## Progress Legend

- `[x]` Completed & Verified
- `[-]` In Progress
- `[ ]` Planned / Not Started

---

## Milestone Overview

| # | Milestone | Priority | Status | Target Crates |
| :---: | :--- | :--- | :---: | :--- |
| 1 | Project Foundation | Critical | `[x]` | Workspace, `rustforge-core`, `rustforge-editor` (entry point), `docs/` |
| 2 | Window and GPU | Critical | `[x]` | `rustforge-renderer`, `rustforge-editor` |
| 3 | Shared Engine Core | Critical | `[x]` | `rustforge-core`, `rustforge-input`, `rustforge-scene` |
| 4 | 2D Renderer | High | `[x]` | `rustforge-renderer-2d`, `rustforge-assets` |
| 5 | 3D Renderer | High | `[x]` | `rustforge-renderer-3d`, `rustforge-assets` |
| 6 | Scene and ECS | High | `[x]` | `rustforge-scene` |
| 7 | 2D Systems | High | `[x]` | `rustforge-physics-2d`, `rustforge-animation`, `rustforge-renderer-2d` |
| 8 | 3D Systems | High | `[x]` | `rustforge-physics-3d`, `rustforge-assets`, `rustforge-renderer-3d`, `rustforge-animation` |
| 9 | Visual Editor | High | `[x]` | `rustforge-editor`, `rustforge-renderer`, `rustforge-core` |
| 10 | Editor Interactions | High | `[x]` | `rustforge-editor`, `rustforge-scene` |
| 11 | Asset Pipeline | Medium | `[x]` | `rustforge-assets`, `rustforge-editor` |
| 12 | Audio and Animation | Medium | `[x]` | `rustforge-audio`, `rustforge-animation`, `rustforge-editor` |
| 13 | Game Runtime | High | `[x]` | `rustforge-runtime`, `rustforge-editor` |
| 14 | Project Management | Medium | `[x]` | `rustforge-project`, `rustforge-editor` |
| 15 | Build and Export | Medium | `[x]` | `rustforge-project`, `rustforge-runtime`, `rustforge-editor` |
| 16 | Optimization and Stability | Medium | `[x]` | All crates |

---

## Detailed Milestone Breakdown

### Milestone 1 — Project Foundation `[x]`
- Initialize Rust Cargo workspace and 14 modular crate skeletons.
- Create root governance and memory documentation (`README.md`, `RULES.md`, `POINT.md`, `ROADMAP.md`, `TODO.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `LICENSE`).
- Create technical documentation structure under `docs/`.
- Configure initial dependencies and workspace lints.
- Implement structured logging and core engine configuration in `rustforge-core`.
- Implement runnable application entry point in `rustforge-editor`.
- Verify `cargo check`, `cargo test`, and `cargo build`.

### Milestone 2 — Window and GPU `[x]`
- Integrate `winit` window lifecycle and event loop.
- Initialize `wgpu` instance, adapter, device, queue, and surface.
- Render clear-color frame and handle window resizing and surface reconfiguration cleanly.

### Milestone 3 — Shared Engine Core `[x]`
- Core math (`glam`) and foundational engine types (`Transform`, IDs, handles).
- Fixed/variable timestep `Time` system.
- Input state foundation (`rustforge-input`).
- Resource registry and ECS foundation.

### Milestone 4 — 2D Renderer `[x]`
- 2D orthographic camera, pixel-perfect projection options.
- Texture loading and sprite sheets.
- Alpha-blended sprite rendering and basic sprite batching.
- Sorting layers and Z-order rendering.

### Milestone 5 — 3D Renderer `[x]`
- 3D perspective/orthographic camera and mesh vertex/index buffers.
- Depth testing and back-face culling.
- Basic lighting (directional/point/spot foundation) and material foundation.

### Milestone 6 — Scene and ECS `[x]`
- Entity creation, deletion, and component storage.
- Parent-child transform hierarchy propagation.
- Scene creation and RON/JSON serialization & deserialization.

### Milestone 7 — 2D Systems `[x]`
- Tilemap grid, layers, painting/erasing data model, and tile collisions.
- 2D sprite frame animation.
- Rapier2D physics world, rigid bodies, box/circle colliders, collision events, and raycasting.
- 2D lighting and 2D particle emitter foundation.

### Milestone 8 — 3D Systems `[x]`
- glTF/GLB mesh, texture, and material importing.
- PBR material pipeline, environment lighting, skybox, and basic shadows.
- Rapier3D physics world, rigid bodies, box/sphere/capsule colliders, and raycasting.
- 3D skeletal animation foundation.

### Milestone 9 — Visual Editor `[x]`
- Native `egui` + `egui-wgpu` + `egui-winit` dark theme UI.
- Main menu bar, toolbar, 2D/3D workspace switcher.
- Scene Viewport, Hierarchy, Inspector, Asset Browser, and Console panels.

### Milestone 10 — Editor Interactions `[x]`
- 2D and 3D object picking/selection.
- Move, Rotate, Scale gizmos and grid snapping.
- Orbit/pan/zoom camera controls (2D & 3D).
- Object creation/deletion, component editing, undo/redo, and asset drag-and-drop.

### Milestone 11 — Asset Pipeline `[x]`
- Asset importing, caching, references, metadata, and editor thumbnails/previews.

### Milestone 12 — Audio and Animation `[x]`
- Audio playback and mixing via Kira (`rustforge-audio`).
- Complete 2D animation state management and 3D skeletal clip playback controls.

### Milestone 13 — Game Runtime `[x]`
- Play, Pause, Resume, Stop lifecycle in editor with isolated runtime scene cloning.
- Runtime input routing, physics stepping, animation updates, and clean state restoration.

### Milestone 14 — Project Management `[x]`
- Create/open/save project manifests, scene management, project settings, and asset organization.

### Milestone 15 — Build and Export `[x]`
- Build configuration, asset bundling, standalone Windows desktop executable packaging, build logs, and verified export testing.

### Milestone 16 — Optimization and Stability `[x]`
- Built-in 120-frame `FrameProfiler` (`rustforge-core`) and floating **Performance Profiler** window with sparkline graph, 1% low FPS, subsystem breakdown, and GPU/memory telemetry.
- Zero-leak in-place 3D material updates (`Renderer3D::update_material`) and cached 2D texture reuse in `sync_entity_gpu`.
- Compact, optimized `[profile.release]` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`).
- Cross-crate integration test suite (`crates/rustforge-editor/tests/engine_integration.rs`) verifying all 14 crates end-to-end (94 tests passed, 0 warnings).
- Complete v1.0.0 documentation audit and live Vulkan + Kira + standalone export verification.

---

## Future Improvements (Post-1.0)
- Linux and macOS verified export targets.
- 3D animation state-machine blending.
- Hot-reloading shaders and scripting/plugin APIs.
- Advanced shadows (cascaded shadow maps) and post-processing stack.
