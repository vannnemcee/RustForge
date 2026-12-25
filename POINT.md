# POINT.md — Persistent Development Memory

> **Last Updated:** 2026-12-25
> **Current Version:** `1.1.0` (`v1.1.0 Alpha`)
> **Current Milestone:** UI Overhaul (Fase 1–4) + Online Starter Assets Downloader + Real-Time 3D Directional PCF Shadow Mapping Completed & Verified (`v1.1.0 Alpha`)

---

## 1. Project Overview

**RustForge Engine** is a custom 2D & 3D game engine and native visual desktop editor built in Rust (`edition = "2024"`). It uses a 14-crate modular Cargo workspace separating core utilities, shared GPU rendering, independent 2D and 3D rendering/physics pipelines, ECS/scene management, asset pipeline, animation, audio, input, isolated runtime, project management, build/export pipeline, and the native `egui` desktop visual editor.

**Git Workflow Rule (User Preference):** Never run `git push` automatically; only push to GitHub (`https://github.com/vannnemcee/RustForge.git`) when explicitly instructed by the user.

---

## 2. Verified Completed Milestones (1–16 — `v1.0.0`)

- **Milestones 1–14 (Verified 2026-12-25):** 14-crate Cargo workspace, `winit 0.30` + `wgpu 24`, shared core/ECS/input/time, 2D batched renderer + Tilemap + Rapier2D + 2D lighting + particles, 3D Cook-Torrance PBR + Skybox + glTF/GLB importer + Rapier3D + 3D skeletal animation, native dark-mode `egui 0.31` visual editor with offscreen `ViewportTarget`, picking/gizmos/grids/Undo-Redo/drag-and-drop, centralized `AssetManager` caching + thumbnail grid + 3D preview, Kira `0.10.8` hardware audio + animation scrubbing, isolated `rustforge-runtime` Play/Pause/Resume/Stop, and `rustforge-project` multi-scene management.
- **Milestone 15 — Build and Export (Verified 2026-12-25):** Standalone `rustforge-player` executable (zero `egui`), `ExportPipeline` manifest/scene/asset bundling, **Build & Export Game...** modal + `--export` CLI, verified Windows x64 `.exe` export running standalone on Vulkan + Kira CPAL.
- **Milestone 16 — Optimization and Stability (`v1.0.0`, Verified 2026-12-25):**
  - **Built-In Performance Profiler (`rustforge-core::profiler` + `rustforge-editor::ui::profiler`):** Added 120-frame ring-buffer `FrameProfiler` computing Avg FPS, **1% Low FPS (p99)**, min/avg/max frame time (`ms`), and per-subsystem timings (**Update/Physics**, **Editor UI**, **GPU Render**). Added floating **Performance Profiler** window (`Window -> Performance Profiler` and Viewport header `Profiler` toggle) with a 120-frame color-coded sparkline graph + 16.67 ms (60 FPS) budget line, subsystem breakdown bars, and live GPU/Asset/Audio/Undo resource counters.
  - **GPU Memory & Material Leak Elimination:** Added `Renderer3D::update_material()`, `mesh_count()`, `material_count()`, and `texture_count()`. Fixed `WindowRunner::sync_entity_gpu` to update existing 3D materials in-place (eliminating material slot leaks during Inspector slider drags) and reuse `gpu_textures_2d` + `AssetManager` cache for 2D sprites (eliminating redundant disk reloads and texture leaks). Fixed duplicate `"Build & Export Game..."` entry in the `Project` menu.
  - **Release Profile Optimization (`Cargo.toml`):** Added `[profile.release]` with `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"` for fast, compact exported standalone release binaries.
  - **Cross-Crate Integration Test Suite (`crates/rustforge-editor/tests/engine_integration.rs`):** Added 4 end-to-end integration tests exercising all 14 workspace crates together (Scene hierarchy + RON/JSON + Undo/Redo; 2D Tilemap + Rapier2D + Animation + Particles + Batching; 3D GLB + AssetManager cache + Skeletal + Rapier3D; Audio + Project + Isolated Runtime + FrameProfiler + ExportPipeline).
  - **Full Hardware Verification (`v1.0.0`):**
    - `cargo check --workspace --offline`: **0 errors, 0 warnings**.
    - `cargo test --workspace --offline`: **94 passed, 0 failed** (90 unit tests + 4 end-to-end integration tests).
    - `cargo build --workspace --offline`: **0 errors, 0 warnings**.
    - Live 3D Editor (`--mode 3d --max-frames 30`): RTX 3050 Vulkan + Kira CPAL, `256.8 FPS`, `avg_frame_ms=6.88`, `9 meshes`, `4,994 tris`, exit `0`.
    - Live 2D Editor (`--mode 2d --max-frames 20`): RTX 3050 Vulkan + Kira CPAL, `149.4 FPS`, `avg_frame_ms=9.09`, `45 sprites` in `4 draw calls`, exit `0`.
    - Standalone Export (`--export projects/default_project` → `default_project.exe --max-frames 20`): **11 files (52.65 MB)**, executed standalone on Vulkan + Kira CPAL at **`1011.4 FPS`**, exit `0`!

---

## 3. Recent Development Progress

### 2026-12-25 — UI Overhaul (Fase 1, Fase 2, & Online Starter Assets Hub Downloader — `v1.1.0 Alpha`)
- **Fase 1 (Bug Fixes — Verified):** Fixed Asset Browser path overlap (`assets/audio`), Asset Preview `DISK...` clipping, blue-on-blue selection/button contrast (`#3B78C2` + white text), and title bar sync in Script mode (`v1.1.0 Alpha`). Added `--width`, `--height`, `--scale` CLI flags and automated headless multi-DPI layout verification across `1280x720` & `1920x1080` at `100%`, `125%`, and `150%`.
- **Fase 2 (Unity Docking Layout & Shortcuts — Verified):** Installed `clippy` and added `egui_dock 0.16` (`features = ["serde"]`). Added monochrome vector icon set (`ui/icons.rs`), dockable/resizable/tabbable Unity panels (`ui/dock.rs` with auto `editor_layout.ron` persistence & `Window -> Reset Layout`), split Project & Console panels (`ui/project_panel.rs`, `ui/console_panel.rs`), 3-zone toolbar (`Pan/Move/Rotate/Scale` | `2D | 3D | Script` | `Play/Pause/Stop`), upgraded Hierarchy (`F2` rename, drag reparent, context menu), 2-column Inspector with searchable `+ Add Component`, and Unity shortcuts (`Q/W/E/R`, `F`, `F2`, `Ctrl+P`, `Ctrl+D`, `Shift+R`, WASD only while RMB held).
- **Online Starter Assets Prerequisite Warning & Downloader (Verified):** Added `crates/rustforge-editor/src/asset_packs.rs` + Project Hub warning banner, `Starter Assets (X/4)` Installs tab, gated `Create Project` button until downloaded, real background HTTPS downloads from `https://raw.githubusercontent.com/vannnemcee/RustForge/main/assets/...` via native `curl.exe` with live `ProgressBar`, atomic `.part` writes, `assets/.rustforge_starter_packs.ron` manifest, and `Reset Status`.
  - Verification: `cargo build --workspace --offline` (0 warnings), `cargo clippy --workspace --offline -- -D warnings` (0 warnings across all 15 crates), `cargo test --workspace --offline` (**102 passed, 0 failed**), all 8 GitHub raw URLs verified `HTTP 200` (`80,151` bytes total), live Vulkan smoke test (`107.9 FPS`, exit `0`).
- **Fase 3 (Fullscreen Native `egui` VS Code-Style Script Editor — Verified):**
  - **Real Parser-Backed Diagnostics & Autocomplete (`rustforge-script/src/analysis.rs`, `lexer.rs`, `parser.rs`):** Added 1-based `(line, col, len)` token spans, fault-tolerant tokenizer, exact-span parser + static semantic checker (unknown `self.*` properties, undefined function calls, duplicate `export var`), and real AST/VM-backed `complete_at(...)` context-aware autocomplete.
  - **Modular VS Code-Style Script Workspace (`crates/rustforge-editor/src/ui/script_editor/{mod.rs, state.rs, editing.rs, highlight.rs, code_area.rs, bottom_panel.rs}`):** Hides Hierarchy & Inspector for fullscreen coding; thin left Activity Bar + collapsible Explorer (`scripts/`, `scenes/`, `rustforge.ron`, `+ New Script`) / Search / API Reference; multi-file tabs with dirty indicator & close; live AST Breadcrumb (`Project > scripts > file.rf > fn name()`); inline Find (`Ctrl+F`) & Replace (`Ctrl+H`); floating Quick Open (`Ctrl+P`, never triggers Play in Script mode); bottom `Problems | Output | Console` panel; Status Bar with `Ln X, Col Y` & real parse status.
  - **VS Code Visual & Typing Polish (Matching User's 3 Screenshots):** Comfortable `22px` line height + wide right-aligned gutter with breathing gap, full-width active-line highlight band + left accent bar + bright active line number, vertical indent guides, wavy red squiggle underlines with hover tooltips, real interactive right-side **Minimap** with syntax-colored miniature lines & viewport slider, Enter auto-indent, bracket/quote auto-close, `Tab` 4-space insert, per-tab Undo/Redo (`Ctrl+Z`/`Ctrl+Y`), `Ctrl+/` comment toggle, and `Ctrl+Space` / automatic caret-anchored Autocomplete popup.
  - Verification: `cargo build --workspace --offline` (0 warnings), `cargo clippy --workspace --offline -- -D warnings` (0 warnings across all 15 crates), `cargo test --workspace --offline` (**110 passed, 0 failed**, including 2 `rustforge-script::analysis`, 5 `script_editor::editing`, and multi-DPI `fase3_fullscreen_script_editor_diagnostics_autocomplete_and_ctrl_p_guard` tests), live Vulkan smoke test (`103.3 FPS`, exit `0`).
- **Per-Frame UI Disk I/O Fix (Verified):** Cached Project folder tree (`folder_tree_cache`), WGSL preview line counts (`shader_line_count_cache`), and Script Explorer file list (`cached_project_files`) in memory — eliminated all per-frame `std::fs::read_dir` calls and boosted live debug FPS back to **214–222 FPS** on RTX 3050 Vulkan.
- **Fase 4 (Unified Single-File Theme & Compact Last-Opened Hub — Verified):**
  - **Single-Source Theme (`crates/rustforge-editor/src/ui/theme.rs`):** Enforced exact requested palette (`#1E1E1E` base, `#252526` panel, `#3C3C3C` input/control, `#3F3F46` border, `#CCCCCC` text, single primary accent `#3B78C2`), 4 px spacing multiples (`SPACE_XS/SM/MD/LG`), `13 px` body/button/monospace typography, max `3 px` corner radius (`RADIUS_MD = 3`), and `22–24 px` row density (`ROW_HEIGHT = 24.0`, `ROW_HEIGHT_COMPACT = 22.0`).
  - **Zero Hardcoded Colors Outside `theme.rs`:** Migrated all 13 UI panel modules (`hierarchy.rs`, `inspector.rs`, `menu_bar.rs`, `ui/mod.rs`, `project_panel.rs`, `project_modals.rs`, `project_hub.rs`, `viewport.rs`, `gizmo.rs`, `profiler.rs`, `script_editor/{mod,code_area,highlight,bottom_panel}.rs`) to `theme::*` tokens; automated audit confirmed **0** `Color32::from_rgb`/`from_rgba*` and **0** `CornerRadius::same(>3)` outside `theme.rs`.
  - **Compact Hub & Last-Opened Sorting (`recent_projects.rs`, `project_hub.rs`):** Replaced large website-style cards with a compact 24 px tool table sorted by persisted last-opened timestamps (`projects/.rustforge_recent.ron`), retaining Delete confirmation, compact template selector, and Starter Assets online prerequisite downloader.
- **Real-Time 3D Directional PCF Shadow Mapping (`v1.1.0 Alpha` — Verified on Vulkan GPU):**
  - Added `assets/shaders/shadow_3d.wgsl` (depth-only directional shadow pass), upgraded `assets/shaders/mesh_3d.wgsl` (3×3 hardware comparison PCF soft shadows with normal-offset + slope bias modulating the directional key light), and synchronized `LightingUniform` in `assets/shaders/skybox.wgsl`.
  - Upgraded `Renderer3D` (`crates/rustforge-renderer-3d/src/renderer.rs`) with a 2048×2048 `Depth32Float` shadow map, comparison sampler, `compute_directional_light_matrix()`, `render_shadow_pass()`, and `shadows_enabled` toggle; added `GpuContext::render_frame_with_prepass_and_depth` so BOTH `rustforge-editor` and standalone `rustforge-player` render real-time 3D cast shadows in a single encoder submission.
  - Added live `Shadows` toggle button in the 3D Viewport top bar (`ui/viewport.rs`) and `Window` menu (`ui/menu_bar.rs`).
  - Verification: `cargo clippy --workspace --offline -- -D warnings` (0 warnings across all 15 crates), `cargo test --workspace --lib --offline` (all library tests passed including new `directional_light_matrix_projects_focus_into_valid_shadow_ndc`), live Vulkan GPU verification via `rustforge-player.exe --project projects/default_project --max-frames 30` (**`662.4 FPS`**, exit `0`, zero WGSL/wgpu errors). Note: linking `target\debug\rustforge.exe` was blocked by Windows `Access is denied (os error 5)` because the user's editor window was still open.

- **New Playable Starter Templates (`Flappy Bird Endless` & `3D FPS Arena` — Verified):**
  - Added 5 new ForgeScript presets (`FlappyBird2D`, `FlappyPipe2D`, `FpsController3D`, `FpsTarget3D`, `FpsBolt3D`) in `crates/rustforge-script/src/templates.rs`.
  - Added `ProjectTemplate::FlappyBird2D` ("Flappy Bird Endless": gravity/flap/tilt bird, 4 endless wrapping pipe pairs with dynamic gap variation, score coins, endless survival ticker) and `ProjectTemplate::FpsArena3D` ("3D FPS Arena": shadowed 3D arena with 4 cover pillars, back wall, `"FpsPlayer"` rig + child 3D blaster barrel, firing plasma bolt, and 3 patrolling target drones) below the existing 5 templates in `crates/rustforge-project/src/templates.rs` (now **7 templates**).
  - Wired automatic First-Person Camera locking onto `"FpsPlayer"` during 3D Play Mode in both `rustforge-editor` (`app.rs`, restoring editor orbit camera on Stop) and standalone `rustforge-player.exe`.
  - Verification: `cargo clippy --workspace --offline -- -D warnings` (0 warnings across all 15 crates), `cargo test --workspace --lib --offline` (**107 passed, 0 failed**, including `all_project_templates_produce_valid_scenes_and_error_free_scripts` validating all 7 templates & scripts). Still NOT pushed to GitHub (`main` remains at `1a34365`).

### 2026-12-25 — Complete Engine Delivery (Milestones 1–16 → `v1.0.0`)
- Pushed Milestones 1–14 (`1a34365`) to `https://github.com/vannnemcee/RustForge.git` (`main`).
- Completed Milestone 15 (Build and Export) and Milestone 16 (Optimization and Stability) locally — **pending user's explicit instruction to commit & `git push`**.

---

## 4. Important Technical Decisions

- **ADR-001–019:** Modular 14-crate workspace, `winit 0.30` + `wgpu 24`, shared core/ECS, 2D & 3D renderers, RON/JSON scenes, Rapier2D/Rapier3D `0.22`, glTF `1.4`, Cook-Torrance PBR + Skybox, `egui 0.31` offscreen `ViewportTarget`, picking/gizmos/Undo, `AssetManager` caching, Kira `0.10` audio, isolated `GameRuntime`, `rustforge.ron` projects, and standalone `rustforge-player` Windows export.
- **ADR-020 (FrameProfiler, In-Place GPU Material Updates, Release LTO/Strip, & Cross-Crate Integration Suite — Milestone 16):**
  - Implemented zero-dependency 120-frame ring-buffer `FrameProfiler` in `rustforge-core` for negligible overhead while exposing p99 1% low FPS and subsystem breakdowns.
  - Replaced `create_material` allocation churn in `sync_entity_gpu` with in-place `Renderer3D::update_material` and cached 2D texture reuse so long editor sessions remain leak-free.
  - Added `crates/rustforge-editor/tests/engine_integration.rs` to validate all 14 crates end-to-end without adding extra dev-dependencies.

*(Full ADRs recorded in `docs/DECISIONS.md`.)*

---

## 5. Known Bugs & Unresolved Issues

- **Linux Export Target:** Intentionally gated on Windows hosts until built and verified on a native Linux environment.
- **Multi-Cascade Shadows (CSM):** Current 3D shadow map uses a single 2048×2048 directional orthographic shadow frustum (`24×24` world units around camera target); cascaded shadow maps for massive open worlds remain a future enhancement.

---

## 6. Post-1.0 Recommended Enhancements

- Commit and push Milestones 15–16 (`v1.0.0`) to GitHub when the user requests it.
- Verify native Linux standalone export on a Linux host.
- Add cascaded shadow maps, 3D animation state-machine blending, and user scripting/plugin hot-reload in `v1.1+`.
