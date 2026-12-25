# RustForge Engine — 2D Workflow

> **Status:** Milestones 4 & 7 Implemented (2D Renderer, Tilemaps, Sprite Animation, Rapier2D Physics, 2D Lighting & 2D Particles); Visual 2D Editor Tools Planned (Milestones 9 & 10)
> **Last Updated:** 2026-12-25

---

## 1. Implemented 2D Capabilities (Milestones 4 & 7)

- **Texture & Sprite Sheet Loading (`rustforge-assets`):** `ImageData` decodes PNG/JPG files or bytes into RGBA8 pixels, and `SpriteSheet` slices uniform or padded/margined sprite grids into normalized UV `Rect`s.
- **2D Batched Rendering (`rustforge-renderer-2d`):**
  - `Camera2D` orthographic projection with zoom, pan, roll, `screen_to_world()`, and `pixel_perfect` snapping.
  - `Sprite` component with UV slicing, RGBA tint/alpha, `sorting_layer`, `z_order`, `flip_x`/`flip_y`, and `pivot`, coalesced into minimal draw calls by `SpriteBatcher`.
- **Layered Tilemap (`Tilemap2D`):**
  - Sparse `BTreeMap` multi-layer tiles (`TileLayer`, `TileCell`), tile painting & erasing, grid snapping (`world_to_cell`, `cell_to_world_center`, `snap_world_to_grid`), solid tile AABB collider extraction (`solid_tile_colliders()`), batched drawing, and RON/JSON save & load.
- **2D Sprite Animation (`rustforge-animation`):**
  - `SpriteAnimationClip` (`frames`, `fps`, `looping`) and `SpriteAnimator` ECS component with named state switching, playback speed scaling, and `Playing`/`Paused`/`Stopped` controls.
- **2D Physics & Collisions (`rustforge-physics-2d` via Rapier2D):**
  - `RigidBody2D` (`Static`, `Dynamic`, `Kinematic`), `Collider2D` (`Box`, `Circle`, restitution, friction, sensor), gravity, impulses, velocity control, `CollisionEvent2D` (`Started`/`Stopped`), `RaycastHit2D`, configurable `pixels_per_meter` scaling, and ECS `Transform` sync.
- **2D Dynamic Lighting & Particles (`rustforge-renderer-2d`):**
  - `Lighting2D` + up to 8 radial colored `PointLight2D` sources evaluated in `assets/shaders/sprite_2d.wgsl`.
  - `ParticleEmitter2D` with continuous rate + burst emission, gravity, and size/color/alpha interpolation.
- **Live 2D Workspace (`cargo run -p rustforge-editor -- --mode 2d` or press `F2`):**
  - 40-tile platformer tilemap backed by 37 static Rapier2D box colliders + interactive jumping `Physics Slime` (`Space`), animated sprite-sheet relic, 3 dynamic 2D point lights (`L` toggle), and continuous + jump/landing particle bursts.

---

## 2. Planned 2D Editor Extensions (Milestones 9 & 10)

- Visual tile palette & mouse tile painting/erasing tools in the native `egui` 2D Workspace.
- 2D grid overlay, snap settings UI, sprite selection, and Move/Rotate/Scale gizmos.
