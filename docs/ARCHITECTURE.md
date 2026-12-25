# RustForge Engine — Architecture

> **Status:** Complete (`v1.0.0` — All 16 Milestones & 14 Crates Active)
> **Last Updated:** 2026-12-25

---

## 1. Architectural Philosophy

RustForge Engine is structured as a **layered, modular Cargo workspace** of 14 crates. Every subsystem owns a strict domain boundary with an acyclic dependency graph (DAG), ensuring:

1. **First-class 2D and 3D separation:** `rustforge-renderer-2d` and `rustforge-renderer-3d` are independent pipelines built over shared GPU context primitives in `rustforge-renderer`. Likewise, `rustforge-physics-2d` (Rapier2D) and `rustforge-physics-3d` (Rapier3D) remain decoupled.
2. **Shared engine foundations:** Core types, math, ECS, scenes, assets, audio, input, animation, and project metadata are shared cleanly across 2D and 3D workflows.
3. **Strict Editor vs. Runtime isolation:** `rustforge-runtime` executes standalone and Play Mode simulations without depending on `rustforge-editor`. Entering Play Mode clones or snapshots scene state so runtime mutations never corrupt editor scene data.

---

## 2. Crate Dependency Graph (Planned Target DAG)

```text
                       ┌──────────────────────┐
                       │   rustforge-editor   │  (Native GUI Editor + Main Binary)
                       └──────────┬───────────┘
                                  │
           ┌──────────────────────┼──────────────────────┐
           ▼                      ▼                      ▼
 ┌───────────────────┐  ┌───────────────────┐  ┌───────────────────┐
 │ rustforge-project │  │ rustforge-runtime │  │  (Editor Gizmos,  │
 └─────────┬─────────┘  └─────────┬─────────┘  │   Workspace UI)   │
           │                      │            └───────────────────┘
           │      ┌───────────────┼───────────────┬───────────────┐
           │      ▼               ▼               ▼               ▼
           │ ┌──────────┐  ┌─────────────┐ ┌─────────────┐ ┌─────────────┐
           │ │ renderer │  │ physics-2d  │ │ physics-3d  │ │   audio /   │
           │ │ 2d & 3d  │  └──────┬──────┘ └──────┬──────┘ │  animation  │
           │ └────┬─────┘         │               │        └──────┬──────┘
           │      ▼               │               │               │
           │ ┌────────────────┐   │               │               │
           │ │   renderer     │   │               │               │
           │ └────┬───────────┘   │               │               │
           │      │               ▼               ▼               ▼
           └──────┼────────►┌───────────────────────────┐   ┌──────────┐
                  │         │      rustforge-scene      │◄──┤  assets  │
                  │         └─────────────┬─────────────┘   └────┬─────┘
                  │                       │                      │
                  ▼                       ▼                      ▼
           ┌──────────────────────────────────────────────────────────┐
           │            rustforge-core  &  rustforge-input            │
           └──────────────────────────────────────────────────────────┘
```

### Active Dependency Edges (`v1.0.0` — All 14 Crates Active)

- `rustforge-editor` → all 13 library crates + `egui`, `egui-wgpu`, `egui-winit`, `winit`, `tracing`, `thiserror`
- `rustforge-runtime` (lib + `rustforge-player` standalone bin, zero `egui`) → `rustforge-animation`, `rustforge-assets`, `rustforge-audio`, `rustforge-core`, `rustforge-input`, `rustforge-physics-2d`, `rustforge-physics-3d`, `rustforge-project`, `rustforge-renderer`, `rustforge-renderer-2d`, `rustforge-renderer-3d`, `rustforge-scene`, `winit`, `tracing`, `thiserror`
- `rustforge-project` → `rustforge-core`, `rustforge-scene`, `serde`, `ron`, `tracing`, `thiserror`
- `rustforge-renderer-2d` → `rustforge-assets`, `rustforge-core`, `rustforge-renderer`, `bytemuck`, `serde`, `ron`, `serde_json`, `tracing`, `thiserror`
- `rustforge-renderer-3d` → `rustforge-assets`, `rustforge-core`, `rustforge-renderer`, `bytemuck`, `tracing`, `thiserror`
- `rustforge-physics-2d` → `rustforge-core`, `rustforge-scene`, `rapier2d`, `serde`
- `rustforge-physics-3d` → `rustforge-core`, `rustforge-scene`, `rapier3d`, `serde`
- `rustforge-audio` → `kira`, `serde`, `tracing`, `thiserror`
- `rustforge-animation` → `rustforge-core`, `serde`
- `rustforge-renderer` → `wgpu`, `pollster`, `tracing`, `thiserror`
- `rustforge-assets` → `rustforge-core`, `gltf`, `image`, `serde`, `thiserror`
- `rustforge-input` → `rustforge-core`
- `rustforge-scene` → `rustforge-core`, `serde`, `ron`, `serde_json`, `thiserror`
- `rustforge-core` → `glam`, `serde`, `tracing`, `tracing-subscriber`, `thiserror`

---

## 3. Crate Responsibilities

| Crate | Kind | Responsibility | Milestone |
| :--- | :--- | :--- | :--- |
| `rustforge-core` | lib | Engine version/metadata, `EngineConfig`, structured `tracing` logging, shared errors, and (M3+) time/ID/math foundations | M1 (Active), M3 |
| `rustforge-renderer` | lib | Shared `wgpu` GPU context, surface management, swapchain, frame lifecycle, common render targets | M2 |
| `rustforge-renderer-2d` | lib | 2D orthographic camera, sprite batching, sprite sheets, tilemap rendering, 2D lighting, 2D particles | M4, M7 |
| `rustforge-renderer-3d` | lib | 3D camera, mesh rendering, depth pass, PBR materials, 3D lighting, shadows, skybox | M5, M8 |
| `rustforge-physics-2d` | lib | Rapier2D world, rigid bodies, box/circle colliders, collision events, 2D raycasting | M7 |
| `rustforge-physics-3d` | lib | Rapier3D world, rigid bodies, box/sphere/capsule colliders, 3D raycasting | M8 |
| `rustforge-scene` | lib | ECS world, entity/component registry, transform hierarchy, RON/JSON scene serialization | M3, M6 |
| `rustforge-assets` | lib | Asset handles, caching, texture/sprite-sheet loading, glTF/GLB model importing | M4, M8, M11 |
| `rustforge-animation` | lib | 2D sprite frame animation, state playback, 3D skeletal animation clips | M7, M8, M12 |
| `rustforge-audio` | lib | Audio backend integration (Kira), sound asset playback, volume/mixing controls | M12 |
| `rustforge-input` | lib | Keyboard, mouse, viewport input state, and action mapping | M3 |
| `rustforge-runtime` | lib | Play/Pause/Resume/Stop simulation loop, isolated scene runtime, standalone execution | M13, M15 |
| `rustforge-project` | lib | Project manifest, scene registry, build settings, and export packaging | M14, M15 |
| `rustforge-editor` | bin + lib | Main executable (`rustforge`), CLI entry point, and (M9+) native `egui` desktop editor | M1 (Active), M2, M9–M10 |

---

## 4. Workspace Policies

- **Rust Edition:** `2024` (resolver `3`, MSRV `1.85`, verified on `rustc 1.100.1`).
- **Safety Policy:** `unsafe_code = "deny"` at the workspace level.
- **Documentation Policy:** `missing_docs = "warn"` across all public items.
- **No Circular Dependencies:** Enforced by Cargo and architecture reviews.
