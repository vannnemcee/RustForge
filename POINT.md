# POINT.md — Persistent Development Memory

> **Last Updated:** 2026-12-25
> **Current Version:** `0.14.0-alpha`
> **Current Milestone:** Milestone 14 — Project Management (Completed & Verified)

---

## 1. Project Overview

**RustForge Engine** is a custom 2D & 3D game engine and native visual desktop editor built in Rust. It uses a 14-crate modular Cargo workspace designed for clean separation between core utilities, shared GPU rendering, separate 2D and 3D rendering/physics pipelines, ECS/scene management, assets, animation, audio, input, runtime, project management, and the native `egui` desktop editor.

---

## 2. Verified Completed Features

- **Milestones 1–13 (Verified 2026-12-25):** Foundation, `winit 0.30` + `wgpu 24`, shared core/ECS, 2D & 3D renderers, Scene hierarchy + RON/JSON save/load, full 2D & 3D systems, native dark-mode `egui 0.31` Visual Editor with offscreen `ViewportTarget` & live FPS overlay, Editor Interactions (picking, gizmos, grids, Undo/Redo, drag-and-drop), Asset Pipeline (caching, thumbnails, 3D turntable preview, validated importing), Kira Audio + live 2D/3D Animation controls, and isolated `rustforge-runtime` Play/Pause/Resume/Stop Mode.
- **Milestone 14 — Project Management (Verified 2026-12-25):**
  - **Versioned Project Manifest & Settings (`rustforge-project::manifest`):**
    - `PROJECT_FORMAT_VERSION = 1`, `PROJECT_MANIFEST_FILENAME = "rustforge.ron"`, `TargetPlatform` (`WindowsX64`, `LinuxX64`), `BuildSettings`, `ProjectSettings` (window title/size, default workspace, startup scene, vsync, master volume), and `ProjectManifest` with RON serialization, schema validation, and file save/load.
  - **Project & Multi-Scene Manager (`rustforge-project::manager`):**
    - `Project` (`manifest_path`, `scenes_dir`, `assets_dir`, `list_scene_files`, `create_scene`, `save_scene`, `load_scene`, `save`) and `ProjectManager` (`create_project`, `open_project`, `ensure_default_project`, `discover_projects`, `sanitize_slug`).
    - Standardized per-project directory structure: `scenes/`, `assets/{models,textures,sprites,audio,materials,shaders}/`, `builds/`, and `rustforge.ron`.
  - **Native Editor Project UI (`rustforge-editor::ui::project_modals`):**
    - Added **New Project Modal**, **Open Project Modal** (auto-discovers projects in `projects/` + custom folder path), and **Project Settings & Scenes Modal** (`Settings & Build` tab editing `rustforge.ron` live + `Project Scenes` tab for creating, switching, and setting the startup scene).
    - Auto-creates/opens `projects/default_project/rustforge.ron` on launch, routes `Save Scene (F5)` / `Reload Scene (F9)` through the active project, and displays active Project & Scene in the Status Bar.
  - Verified with `cargo check --workspace --offline`, `cargo test --workspace --offline` (**86 passed, 0 failed**, all 14 crates active!), `cargo build --workspace --offline` (0 warnings), live 3D Vulkan + Kira run (`Created new RustForge project default_project`, `avg_fps=239.1`), and live 2D Vulkan + Kira run (`Opened RustForge project default_project scenes=1`, `avg_fps=175.4`).

---

## 3. Recent Development Progress

### 2026-12-25 — Session 1 (Milestones 1–14 Complete)
- Completed Milestones 1 through 14 sequentially with **all 14 workspace crates actively implemented**, zero compiler warnings, 86 passing unit tests, and verified live Vulkan + Kira CPAL execution on Windows.

---

## 4. Important Technical Decisions

- **ADR-001–017:** Modular 14-crate workspace, `winit 0.30` + `wgpu 24`, shared core/ECS, 2D & 3D pipelines, RON/JSON scenes, Rapier2D/Rapier3D `0.22`, glTF `1.4`, Cook-Torrance PBR + Skybox, `egui 0.31` offscreen `ViewportTarget` + live `ConsoleLogLayer`, document-snapshot `UndoHistory` & viewport-projected gizmos, deterministic `AssetId` two-tier caching, Kira `0.10` audio + WAV SFX synth, isolated `GameRuntime`.
- **ADR-018 (Versioned RON `rustforge.ron` Project Manifest & Auto-Bootstrapped Default Project):**
  - Stored all project metadata, window settings, startup scene, scene list, and Milestone 15 `BuildSettings` in a single human-readable, versioned `rustforge.ron` manifest (`PROJECT_FORMAT_VERSION = 1`).
  - Auto-ensured `projects/default_project/rustforge.ron` on editor startup so Save/Reload, Project Settings, and Multi-Scene management work immediately without blocking startup behind a mandatory launcher wall.

*(Full ADRs recorded in `docs/DECISIONS.md`.)*

---

## 5. Conversation Summaries

- **2026-12-25 — Milestones 1–14:** Built all 14 workspace crates from scratch through Project Management (`rustforge-project`), leaving only **Milestone 15 — Build and Export** and **Milestone 16 — Optimization and Stability**.

---

## 6. Known Bugs & Unresolved Issues

- **Clippy Component Missing:** `cargo-clippy.exe` is not installed on `stable-x86_64-pc-windows-gnu` (`rustup component add clippy`).

---

## 7. Next Development Tasks

1. **Begin Milestone 15 — Build and Export:**
   - Implement a real standalone Windows game player binary (`rustforge-player` in `crates/rustforge-runtime/src/bin/rustforge_player.rs` or dedicated standalone runtime binary) that reads an adjacent `game_bundle.ron` + `assets/` + `scenes/` directory and boots directly into the packaged game (NO `egui` editor UI — pure fullscreen/windowed standalone `wgpu` + `winit` + `GameRuntime` + Kira audio executable!).
   - Implement `ExportPipeline` in `crates/rustforge-project/src/export.rs` that validates the project & startup scene, builds/copies the standalone Windows `.exe` renamed to `<executable_name>.exe`, packages all project + default assets & scenes into `<project>/<output_dir>/<target>/`, writes a build manifest & structured build logs, and reports errors cleanly.
   - Add **`Project -> Build & Export...`** modal in `rustforge-editor` with live build logs, error reporting, and **actually compile, export, and execute a real standalone Windows `.exe` build to verify it works!**
