# RustForge Engine — Core Systems

> **Status:** Milestones 1–6 Implemented (`rustforge-core`, `rustforge-renderer`, `rustforge-renderer-2d`, `rustforge-renderer-3d`, `rustforge-assets` PNG/JPG, `rustforge-input`, `rustforge-scene` Hierarchy & RON/JSON Serialization); Remaining Subsystems Planned (Milestones 7–15)
> **Last Updated:** 2026-12-25

---

## 1. Implemented Systems (Milestones 1–3)

### 1.1 Engine Metadata, Configuration & Errors (`rustforge-core::config`, `error`)
- `EngineInfo`: Compile-time engine name, version, OS, and CPU architecture.
- `WorkspaceMode`: `Mode2D` and `Mode3D` editing contexts.
- `LogLevel` & `EngineConfig`: Validated startup configuration (title, window size, default workspace, log level).
- `CoreError` / `CoreResult`: Typed `thiserror` error definitions.

### 1.2 Structured Logging (`rustforge-core::logging`)
- Powered by `tracing` and `tracing-subscriber` (`env-filter`, `fmt`, `std`, `smallvec`), honoring `RUST_LOG` overrides and supporting idempotent initialization in tests.

### 1.3 Math & Shared Primitives (`rustforge-core::types`)
- Re-exports `glam 0.29` (`Vec2`, `Vec3`, `Vec4`, `Quat`, `Mat3`, `Mat4`, `UVec2`, `IVec2`).
- `Transform`: Shared 2D/3D spatial transform (`translation`, `rotation`, `scale`) with `to_mat4()`, `mul_transform()`, basis vectors (`forward`, `right`, `up`), 2D helpers (`from_xy`, `from_xy_rotation`), and `YXZ` Euler degree helpers.
- `Color`: Linear RGBA `f32` color with `from_rgba8` and `to_array`.
- `Rect`: 2D axis-aligned rectangle for sprite UVs, tile bounds, and 2D hit tests.

### 1.4 Time System (`rustforge-core::time`)
- `Time`: Tracks variable frame `delta`, `raw_delta`, total `elapsed`, `frame_count`, exponentially smoothed `fps`, configurable `time_scale` and `max_delta_seconds` spiral-of-death clamp, plus a `60 Hz` fixed-timestep accumulator (`consume_fixed_step()`, `fixed_alpha()`).

### 1.5 Resource Management (`rustforge-core::resource`)
- `Handle<T>`: Lightweight `Copy` generational handle preventing stale-handle aliasing.
- `ResourcePool<T>`: Generational arena for storing assets/resources with slot reuse and iteration.
- `Resources`: Type-erased `TypeId`-keyed singleton container for global engine systems (`Time`, `InputState`, `ActionMap`, etc.).

### 1.6 Input System (`rustforge-input`)
- Backend-agnostic `KeyCode` and `MouseButton` enums decoupled from `winit`.
- `InputState`: Per-frame `is_key_down`, `is_key_just_pressed`, `is_key_just_released`, mouse buttons, cursor position, frame `mouse_delta`, `scroll_delta`, `key_axis`, `begin_frame()`, and `clear_all()`.
- `ActionMap` & `InputBinding`: Logical action bindings supporting multiple triggers per action and signed axis queries.
- `rustforge-editor::input_bridge`: Maps live `winit` events into `InputState`.

### 1.7 Scene, Hierarchy & Serialization (`rustforge-scene` — Milestones 3 & 6)
- Generational `Entity` and `EntityAllocator`, blanket `Component` trait, and `unsafe`-free `World` (`spawn`, `despawn`, `query`, `query_mut`, `query_two`).
- Parent-child hierarchy (`Parent`, `Children`, `GlobalTransform`): cycle-safe `set_parent()`, `remove_parent()`, `root_entities()`, `despawn_recursive()`, and top-down `propagate_transforms()`.
- High-level `Scene` + `GameObjectKind` factory presets for 2D and 3D objects (`Empty`, `Sprite2D`, `Camera2D`, `Light2D`, `Cube3D`, `Sphere3D`, `Plane3D`, `Cylinder3D`, `Capsule3D`, `Camera3D`, `DirectionalLight3D`, `PointLight3D`, `SpotLight3D`).
- Versioned `SceneDocument` (`SCENE_FORMAT_VERSION = 1`) supporting human-readable `.ron` and `.json` string & file save/load (`save_to_file`, `load_from_file`).

---

## 2. Planned Engine Systems (Not Yet Implemented)

| System | Crate(s) | Planned Milestone |
| :--- | :--- | :--- |
| 2D Tilemap, Sprite Animation, Rapier2D & 2D Lighting | `rustforge-physics-2d`, `rustforge-animation`, `rustforge-renderer-2d` | Milestone 7 |
| glTF/GLB, PBR, Rapier3D & 3D Skeletal Foundation | `rustforge-physics-3d`, `rustforge-assets`, `rustforge-renderer-3d`, `rustforge-animation` | Milestone 8 |
| Native `egui` Visual Editor & Interactions | `rustforge-editor` | Milestones 9 & 10 |
| Full Asset Pipeline & Previews | `rustforge-assets`, `rustforge-editor` | Milestone 11 |
| Audio System (Kira) & Animation Controls | `rustforge-audio`, `rustforge-animation` | Milestone 12 |
| Isolated Game Runtime (Play/Pause/Stop) | `rustforge-runtime`, `rustforge-editor` | Milestone 13 |
| Project Management & Export Pipeline | `rustforge-project`, `rustforge-runtime` | Milestones 14 & 15 |
