# RustForge Engine — Editor Guide

> **Status:** Native `egui 0.31` Visual Desktop Editor & Full Interactions Active (Milestones 9 & 10)
> **Last Updated:** 2026-12-25

---

## 1. Launching the Visual Editor

```powershell
# Launch native dark-mode Visual Editor (default 3D Workspace)
cargo run -p rustforge-editor

# Launch directly in 2D Workspace with debug logging
cargo run -p rustforge-editor -- --mode 2d --log-level debug

# Show CLI flags or engine version
cargo run -p rustforge-editor -- --help
cargo run -p rustforge-editor -- --version

# Smoke-test GPU + egui rendering and exit cleanly after N frames
cargo run -p rustforge-editor -- --max-frames 30
```

---

## 2. Editor Panels & Workflows (Active in Milestone 9)

- **Main Menu Bar:**
  - `File`: New Default Scene, Save Scene (`F5`), Load Scene (`F9`), Exit (`Esc`).
  - `Edit`: Duplicate Selected, Delete Selected, Reset Active Camera (`R`).
  - `Project`: Switch 2D/3D Workspace, toggle 2D Lighting (`L`), 2D Pixel-Perfect (`P`), 3D Skybox (`B`), 3D Orthographic (`O`).
  - `GameObject`: Create Empty, 2D Sprite/Camera/Light, 3D Cube/Sphere/Plane/Cylinder/Capsule/Camera, Directional/Point/Spot Lights, and Imported GLB Pyramid.
  - `Component`: Add `Sprite 2D`, `Mesh 3D`, `Light`, or `Camera` components to the selected entity.
  - `Window`: Show/hide Hierarchy, Inspector, Bottom Dock, and Viewport FPS Overlay.
  - `Help`: Controls & Shortcuts reference modal and About RustForge Engine modal.
- **Toolbar:** Save, `Move`/`Rotate`/`Scale` tool selector, `Play`/`Pause`/`Stop` simulation controls, quick physics impulse (`Jump Slime` / `Bounce Ball`), and `2D Workspace` / `3D Workspace` switcher.
- **Scene Viewport:** Displays the live offscreen 2D or 3D GPU render target, automatically resizing the GPU viewport, camera aspect ratio, and depth buffer as panels are resized. Includes a toggleable **Live FPS & Render Stats Overlay** (FPS, frame ms, sprites/draws/tiles/physics in 2D; meshes/triangles/physics/tool in 3D).
- **Hierarchy Panel (Left):** Parent-child entity tree with search filter, `+ Add` quick creation, active toggle, double-click inline renaming, and right-click context menu (Rename, Create Child, Duplicate, Unparent, Delete).
- **Inspector Panel (Right):** Live editing of `Name`, `Active`, `Transform` (Position, Euler Rotation, Scale, Reset), `SpriteComponent2D`, `MeshComponent3D` (primitive, PBR base color, roughness, metallic), `LightComponent`, and `CameraComponent` with immediate live GPU sync.
- **Bottom Dock (Asset Browser & Console):**
  - **Asset Browser:** Browse `assets/` and `projects/`, filter by text or type (`Models`, `Textures`, `Scenes`, `Shaders`), spawn `.glb`/`.gltf` models into the 3D scene, or load `.ron` scenes directly.
  - **Console Panel:** Streams live `tracing` engine logs (`ERROR`, `WARN`, `INFO`, `DEBUG`) with level filters, search, auto-scroll, and Clear.
- **Bottom Status Bar:** Displays simulation state (`[PLAY]`/`[PAUSED]`/`[EDIT]`), live FPS & frame time, active scene, entity count, workspace mode, engine version, and GPU adapter name.

---

## 3. Keyboard & Viewport Controls

- Hover over the **Scene Viewport** to navigate the camera without interfering with Inspector or search text boxes:
  - **`F2`** — Switch between 2D and 3D Workspaces.
  - **`F5` / `F9`** — Save / Load `projects/default_scene.ron`.
  - **`Space`** — Bounce 3D Rapier3D Physics Sphere (3D) or jump 2D Rapier2D Slime + particle burst (2D).
  - **Right-Drag / Arrow Keys / `Q`, `E`** — Orbit 3D camera.
  - **`WASD`** — Pan camera (`XY` in 2D, `XZ` ground plane in 3D).
  - **Mouse Wheel / `=` / `-`** — Zoom camera.
  - **`B` / `O`** — Toggle 3D Skybox / Perspective-Orthographic projection.
  - **`L` / `P`** — Toggle 2D Dynamic Lighting / Pixel-Perfect snapping.
  - **`R`** — Reset active camera and respawn the active physics body.
  - **`Esc`** — Close the editor cleanly.

---

## 4. Editor Interactions (Active in Milestone 10)

- **Direct Picking:** Left-click any 3D mesh or 2D sprite inside the Scene Viewport to select it directly.
- **Interactive Gizmos (`1` Move / `2` Rotate / `3` Scale):** Drag the color-coded X/Y/Z axis arrows, rotation rings, scale handles, or 2D center handle directly inside the viewport.
- **Grids, XYZ Triad & Snap:** Toggle `Grid (G)` and `Snap (X)` in the viewport header (supports `0.25/0.5/1.0` 3D steps, `8/16/24/48 px` 2D steps, and `15°` rotation snap).
- **Undo / Redo (`Ctrl+Z` / `Ctrl+Y`):** 64-step history accessible from the Toolbar, `Edit` menu, and keyboard shortcuts.
- **Drag-and-Drop:** Drag `.glb`/`.gltf`, `.png`/`.jpg`, or `.ron` files from the Asset Browser into the Scene Viewport, or drag entity rows in Hierarchy to reparent/unparent.
- **Camera Pan:** Middle-mouse drag or `WASD` pans in both 2D and 3D workspaces.
