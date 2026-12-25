# RustForge Engine — Architecture Decision Records (ADRs)

This document records significant architectural, dependency, and design decisions made during the development of **RustForge Engine**.

---

## ADR-001: 14-Crate Modular Cargo Workspace

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** RustForge requires first-class 2D and 3D pipelines, an isolated game runtime, and a native desktop visual editor without collapsing into a monolithic crate.
- **Decision:** Create the full 14-crate workspace layout upfront (`rustforge-core`, `rustforge-renderer`, `rustforge-renderer-2d`, `rustforge-renderer-3d`, `rustforge-physics-2d`, `rustforge-physics-3d`, `rustforge-scene`, `rustforge-assets`, `rustforge-animation`, `rustforge-audio`, `rustforge-input`, `rustforge-runtime`, `rustforge-project`, `rustforge-editor`). Unimplemented future crates expose only honest crate metadata until their target milestone starts.
- **Consequences:** Clear ownership boundaries, faster incremental compilation, strict prevention of circular dependencies, and zero fake placeholder systems.

---

## ADR-002: Incremental Dependency Adoption

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Adding all heavy crates (`wgpu`, `winit`, `rapier2d`, `rapier3d`, `egui`, `kira`, `gltf`) in Milestone 1 before any code uses them bloats build times, creates unused dependency warnings, and risks version drift before those milestones begin.
- **Decision:** Add external crates to `[workspace.dependencies]` and member manifests only when their milestone begins (also keeping Cargo 1.100's `unused_workspace_dependencies` lint completely warning-free):
  - **Milestone 1:** `tracing` (`0.1`), `tracing-subscriber` (`0.3`, `default-features = false`, features `["env-filter", "fmt", "std", "smallvec"]`), `thiserror` (`2`).
  - **Future Milestones:** `winit`, `wgpu`, `glam`, `serde`, `ron`, `image`, `gltf`, `rapier2d`, `rapier3d`, `egui`, `egui-wgpu`, `egui-winit`, `kira`.
- **Consequences:** Milestone 1 compiles quickly with minimal dependencies, zero warnings, and no unnecessary `windows-sys` coupling from optional ANSI color support, while staying strictly aligned with the chosen technology stack.

---

## ADR-003: Structured Logging via `tracing`

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Both headless runtime diagnostics and the future native Editor Console Panel (Milestone 9) need structured, filterable log output (info, warning, error, runtime, and build logs).
- **Decision:** Use `tracing` and `tracing-subscriber` in `rustforge-core::logging` rather than a plain `log`/`env_logger` setup.
- **Consequences:** Supports composable `Layer` sinks so the Editor Console Panel can capture live structured engine events in Milestone 9 without changing any log macro call sites.

---

## ADR-004: Rust Edition 2024, Resolver 3, and Workspace Lints

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** The local toolchain is `rustc 1.100.1` / `cargo 1.100.1`. `RULES.md` requires idiomatic Rust, minimal `unsafe` usage, and well-documented public APIs.
- **Decision:** Configure `edition = "2024"`, `resolver = "3"`, `rust-version = "1.85"`, `unsafe_code = "deny"`, `missing_docs = "warn"`, and Clippy `all` in the root `Cargo.toml` and inherit them across every workspace crate via `[lints] workspace = true`.
- **Consequences:** Consistent code quality, compiler-enforced safety, and clean API documentation across all 14 crates from day one.

---

## ADR-005: `rustforge-editor` as Dual Library + Binary (`rustforge`)

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** The desktop application needs a runnable entry point in Milestone 1 (`cargo run`), while editor logic (CLI argument parsing, future UI state, workspace panels) should remain unit-testable as a library.
- **Decision:** Structure `rustforge-editor` with both `src/lib.rs` (testable application/CLI/editor modules) and `src/main.rs` (thin binary entry point named `rustforge`).
- **Consequences:** Enables clean unit testing of CLI argument handling and startup workflows without spawning child processes in every test.

---

## ADR-006: `wgpu 24` + `winit 0.30` Owned Surface (`Arc<Window>`) & Self-Contained GNU Linking

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 2 introduces native windowing (`winit 0.30`) and GPU rendering (`wgpu`). In `winit 0.30`, windows are created lazily inside `ApplicationHandler::resumed`, making borrowed `&Window` lifetimes awkward without `unsafe` lifetime transmutes. Additionally, on `x86_64-pc-windows-gnu` with WinLibs installed via `winget` under user directories containing spaces, WinLibs's `gcc.exe` fails to quote its internal `default-manifest.o` path.
- **Decision:**
  1. Pin `winit = "0.30"`, `wgpu = "24"`, and `pollster = "0.4"` — an established, mutually compatible combination that also aligns with `egui 0.31` / `egui-wgpu 0.31` planned for Milestone 9.
  2. Store `Arc<Window>` in `rustforge-editor` and pass `Arc::clone(&window)` into `GpuContext<'static>`, keeping `unsafe_code = "deny"` intact.
  3. Add `.cargo/config.toml` setting `rustflags = ["-C", "link-self-contained=yes"]` for `x86_64-pc-windows-gnu` so Rust's self-contained linker handles final linking while WinLibs's `dlltool.exe` + `as.exe` on `PATH` handle `raw-dylib` imports cleanly.
- **Consequences:** Zero `unsafe` code for GPU surface management and reliable zero-config builds on Windows GNU toolchains even when user profile paths contain spaces.

---

## ADR-007: Backend-Agnostic `rustforge-input` & 100% Safe Generational ECS

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 3 establishes shared core types (`glam 0.29`), `Time`, resource management, input, and the ECS foundation. Input and ECS must be usable in both the visual editor (`winit`), standalone runtimes, and deterministic headless unit tests without violating `unsafe_code = "deny"`.
- **Decision:**
  1. Keep `rustforge-input` completely decoupled from `winit` using engine-native `KeyCode`/`MouseButton` enums and `InputState`/`ActionMap`, translating `winit` events inside `rustforge-editor::input_bridge`.
  2. Implement `rustforge-core::resource` (`Handle<T>`, `ResourcePool<T>`, `Resources`) and `rustforge-scene::ecs` (`Entity`, `EntityAllocator`, `World`) using generational indices and `TypeId`-keyed trait-object stores with zero `unsafe` code.
  3. Adopt `glam = "0.29"` as the shared math crate across 2D and 3D pipelines.
- **Consequences:** All core simulation, input, and ECS systems are fast to compile, 100% safe, and fully unit-testable without creating a window.

---

## ADR-008: 2D Batched Sprite Renderer & CPU/GPU Asset Separation

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 4 introduces PNG/JPG texture decoding, sprite sheets, orthographic 2D camera projection, alpha blending, sorting layers, and sprite batching.
- **Decision:**
  1. Keep CPU-side image decoding (`image 0.25`, `png` and `jpeg` features only) and `SpriteSheet` UV slicing in `rustforge-assets` so asset importers have no GPU dependency.
  2. Keep GPU texture upload (`Texture2D`), `Camera2D`, `Sprite`, `SpriteBatcher`, and `Renderer2D` in `rustforge-renderer-2d`, embedding `assets/shaders/sprite_2d.wgsl` via `include_str!` so shader sources live in `assets/shaders/` while working regardless of current working directory.
  3. Add `GpuContext::render_frame(|pass| ...)` in `rustforge-renderer` and keep `Renderer2D::render(&self, pass: &mut wgpu::RenderPass<'_>)` lifetime-clean using `wgpu 24`'s short-borrow pass methods.
- **Consequences:** 2D sprite batching is unit-testable without a GPU, draw calls coalesce automatically per texture/layer, and the shared swapchain pass stays extensible for Milestone 5 (3D) and Milestone 9 (`egui`).

---

## ADR-009: Dynamic-Offset 3D Object Uniforms & Shared Depth Pass

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 5 introduces multi-object 3D mesh rendering with per-object transforms, normal matrices, materials, depth testing, and lighting. Creating individual uniform buffers or bind groups per entity each frame causes unnecessary allocations and state churn.
- **Decision:**
  1. Extend `GpuContext` with `DEPTH_FORMAT = Depth32Float`, `create_depth_texture()`, and `render_frame_with_depth()` so swapchain acquisition and submission remain centralized in `rustforge-renderer`.
  2. Pack all per-object `ObjectUniform` structs into a single dynamic-offset GPU uniform buffer aligned to `device.limits().min_uniform_buffer_offset_alignment`, binding `@group(1)` with a dynamic offset per draw call.
  3. Embed `assets/shaders/mesh_3d.wgsl` via `include_str!` and keep 5 procedural 3D primitives (`cube`, `checkered_plane`, `uv_sphere`, `cylinder`, `capsule`) unit-tested for outward CCW winding.
- **Consequences:** Zero per-frame GPU buffer allocations in steady state, clean separation between 2D and 3D pipelines, and guaranteed outward-facing geometry under back-face culling.

---

## ADR-010: Data-Driven Serializable Scene Components & GPU Rehydration

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 6 requires saving and loading scenes (including parent-child transform hierarchies) to RON/JSON without coupling `rustforge-scene` to `wgpu` GPU handles (`TextureHandle`, `MeshHandle`, `MaterialHandle`), while also preparing clean scene cloning for isolated Play Mode in Milestone 13.
- **Decision:**
  1. Store GPU-agnostic serializable descriptors (`SpriteComponent2D`, `MeshComponent3D`, `CameraComponent`, `LightComponent`) in `rustforge-scene`, with `serde` derives on `rustforge-core` math/transform primitives (`glam/serde`).
  2. Serialize entity hierarchies in top-down parent-before-child order inside a versioned `SceneDocument` (`SCENE_FORMAT_VERSION = 1`), referencing parents by stable array indices rather than raw runtime `Entity` IDs.
  3. Support both pretty-printed `.ron` (`ron 0.10`, default) and `.json` (`serde_json 1`) selected automatically by file extension, and rehydrate GPU render components inside `rustforge-editor` upon loading.
- **Consequences:** `rustforge-scene` remains 100% GPU-free and headless-testable, saved `.ron` scenes are human-readable and git-diffable, and live Save (`F5`) / Load (`F9`) works cleanly with zero leaked GPU handles.

---

## ADR-011: Rapier2D `0.22` Pixel-Scale Physics, WGSL 2D Lighting & Compact Dev Profile

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 7 requires Rapier2D physics, layered tilemaps with tile collision, 2D sprite animation, 2D lighting, and 2D particles. Additionally, full DWARF debug info across third-party graphics/physics crates bloated `target/` to 6.47 GB on Windows GNU.
- **Decision:**
  1. Pin `rapier2d = "0.22"` (matching `rapier3d = "0.22"` planned for Milestone 8), use `rapier2d::na::{Point2, Vector2}` directly without adding a separate `nalgebra` dependency, and provide configurable `pixels_per_meter` scaling inside `PhysicsWorld2D`.
  2. Extend `assets/shaders/sprite_2d.wgsl` with `@group(0) @binding(1)` supporting ambient light + up to 8 radial `PointLight2D` sources (defaulting to `Lighting2D::unlit()`).
  3. Configure `[profile.dev]` (`debug = "line-tables-only"`, external dependencies `debug = false`, `opt-level = 1`) in root `Cargo.toml`.
- **Consequences:** Pixel-coordinate 2D worlds simulate cleanly in SI meters, 2D scenes gain hardware-accelerated dynamic lighting with zero extra draw passes, and `target/` shrinks from 6.47 GB to ~1.36 GB with ~2x higher debug FPS.

---

## ADR-012: Cook-Torrance PBR, glTF `1.4`, Rapier3D `0.22` & Procedural Skybox

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 8 introduces glTF/GLB model importing, PBR materials with texture mapping, multi-light 3D shading, skybox/environment lighting, Rapier3D physics, and 3D skeletal animation.
- **Decision:**
  1. Use `gltf = "1"` (`import`, `utils`, `names`) in `rustforge-assets` to keep glTF/GLB parsing GPU-agnostic, converting all glTF image formats into `ImageData` RGBA8 and auto-computing smooth normals when missing.
  2. Upgrade `assets/shaders/mesh_3d.wgsl` to Cook-Torrance microfacet PBR (GGX/Smith/Schlick) with `@group(2)` `Texture3D` albedo binding (defaulting to a built-in `1x1` white texture) and simultaneous Directional + Point + Spot lights.
  3. Render `assets/shaders/skybox.wgsl` as a full-screen triangle at clip depth `z = 1.0` (`CompareFunction::LessEqual`, depth write disabled) after opaque meshes so early-Z skips occluded skybox fragments.
  4. Pin `rapier3d = "0.22"` matching `rapier2d = "0.22"`, using `rapier3d::na` directly, and place 3D skeletal animation (`Skeleton`, `AnimationClip3D`, `SkeletalAnimator`) in `rustforge-animation`.
- **Consequences:** Imported `.glb`/`.gltf` models render directly in `Renderer3D`, 2D and 3D physics share symmetrical APIs, and the 3D viewport has realistic lighting and atmospheric depth ready for the Milestone 9 native `egui` Visual Editor.

---

## ADR-013: Native `egui 0.31` Visual Editor, Offscreen `ViewportTarget` & Live Console Layer (Milestone 9)

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 9 transitions RustForge from a full-window renderer preview into a native desktop visual editor with resizable panels (Menu Bar, Toolbar, Hierarchy, Inspector, Asset Browser, Console, and an embedded live 2D/3D Scene Viewport with on-screen FPS/stats).
- **Decision:**
  1. Pin `egui = "0.31"`, `egui-wgpu = "0.31"`, and `egui-winit = "0.31"` to align cleanly with the existing `wgpu 24` and `winit 0.30` stack without version upgrades.
  2. Introduce `rustforge_renderer::ViewportTarget` (`RENDER_ATTACHMENT | TEXTURE_BINDING`) and `GpuContext::submit_frame(...)` so `Renderer2D` and `Renderer3D` remain completely `egui`-agnostic while rendering Pass 1 into an offscreen viewport texture registered as an `egui::TextureId`, followed by Pass 2 compositing the `egui` UI onto the swapchain.
  3. Enable `tracing-subscriber`'s `"registry"` feature and attach a thread-safe `ConsoleLogLayer` ring buffer inside `rustforge_core::init_logging()` so all crate logs appear live in both stderr and the editor Console panel.
  4. Decouple UI button/menu interactions through an `EditorAction` queue drained after `egui::Context::run()` to avoid borrow conflicts between `egui`, `Scene`, `GpuContext`, and physics worlds.
- **Consequences:** Resizing any editor panel automatically resizes the offscreen viewport texture, camera aspect ratio, and 3D depth buffer cleanly; live FPS and render stats display directly inside the viewport; and every UI control executes real scene/GPU/physics mutations.

---

## ADR-014: Document-Snapshot `UndoHistory` & Viewport-Projected Interactive Gizmos (Milestone 10)

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 10 requires direct 2D/3D viewport picking, Move/Rotate/Scale gizmos, grid/axis guides, Undo/Redo, and drag-and-drop workflows across both 2D and 3D workspaces.
- **Decision:**
  1. Implement `UndoHistory` (`crates/rustforge-editor/src/history.rs`) using bounded 64-entry `SceneDocument` snapshots rather than ad-hoc per-field inverse commands, ensuring structural mutations (recursive delete, reparenting, component add/remove, transform edits, asset spawns) restore cleanly via the verified `Scene::from_document` + GPU/physics rehydration path.
  2. Implement 2D/3D picking, near-plane clipped 3D floor grid, 3D XYZ orientation triad, 2D adaptive grid, and interactive Move/Rotate/Scale gizmos in `crates/rustforge-editor/src/ui/gizmo.rs` rendered onto the `egui` viewport `Painter` using `Camera3D` / `Camera2D` projection matrices.
  3. Synchronize manual Transform edits (via gizmos or Inspector) back into Rapier2D and Rapier3D bodies (`SyncPhysicsFromEntity`) so physics entities respond immediately while editing.
- **Consequences:** Gizmos stay razor-sharp at any DPI scale and constant screen size at any camera distance, Undo/Redo is rock-solid across complex hierarchies, and drag-and-drop asset placement lands accurately under the cursor in both 2D and 3D scenes.

---

## ADR-015: Deterministic `AssetId`, Two-Tier CPU/GPU Caching & Validate-Before-Copy Importing (Milestone 11)

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 11 requires centralized asset references, deduplicated caching for textures and 3D models, validated importing, and live thumbnails/previews in the editor Asset Browser.
- **Decision:**
  1. Derive `AssetId` from a deterministic 64-bit FNV-1a hash of forward-slash normalized paths (`normalize_asset_path`) so Windows (`\`) and Unix (`/`) paths produce identical handles across serialization, CPU caches, UI thumbnails, and GPU handle caches.
  2. Keep `AssetManager` inside `rustforge-assets` completely GPU- and UI-agnostic (caching `Arc<ImageData>` and `Arc<ModelData>` with hit/miss telemetry), while `rustforge-editor` maintains lightweight GPU (`HashMap<AssetId, TextureHandle / CachedGpuModel3D>`) and UI thumbnail (`HashMap<AssetId, egui::TextureHandle>`) caches keyed by the same `AssetId`.
  3. Validate `.png`/`.jpg` and `.glb`/`.gltf` assets through `ImageData` and `ModelData` decoders *before* copying them into `assets/<subdir>/` during `import_file`.
- **Consequences:** Repeated spawns of the same sprite or `.glb` model reuse both CPU and GPU resources cleanly, invalid files are rejected before polluting project folders, and Asset Browser previews work instantly with zero frame stalls.

---

## ADR-016: Kira `0.10` Audio Engine with Headless Fallback & Built-In WAV SFX Synthesis (Milestone 12)

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 12 requires cross-platform audio playback and management alongside full 2D sprite and 3D skeletal animation controls in the editor.
- **Decision:**
  1. Adopt `kira = "0.10"` (`cpal`, `wav`, `ogg`, `mp3`, `flac`) inside `rustforge-audio`, exposing an ergonomic `AudioEngine` with linear-to-dB master gain, mute, clip caching, and automatic silent/headless fallback if an audio output device is unavailable.
  2. Include a lightweight pure-Rust PCM 16-bit WAV synthesizer (`synth.rs`) that populates `assets/audio/jump.wav`, `bounce.wav`, and `chime.wav` on first launch so audio playback and Asset Browser previews work out of the box without storing binary audio blobs in Git.
  3. Expose frame/timeline scrubbing and clip switching APIs on `SpriteAnimator` and `SkeletalAnimator` in `rustforge-animation` so the Inspector drives live 2D and 3D animation previewing even while simulation is paused.
- **Consequences:** Hardware CPAL audio initializes cleanly on Windows, unit tests decode real WAV files headlessly, and both 2D and 3D animations are inspectable and scrubbable directly in the editor.

---

## ADR-017: Isolated `GameRuntime` for Editor Play Mode & Standalone Exports (Milestone 13)

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 13 requires full Play, Pause, Resume, and Stop execution inside the editor while strictly guaranteeing that runtime physics, gameplay, or temporary Inspector edits never corrupt the original editing scene.
- **Decision:**
  1. Implement `GameRuntime` in `rustforge-runtime` with zero dependencies on `egui` or `rustforge-editor`, so the same runtime crate can power both Editor Play Mode and exported standalone games (Milestone 15).
  2. On `play()`, capture a `SceneDocument` snapshot of the editor scene, instantiate a cloned runtime `Scene`, and build independent Rapier2D and Rapier3D physics worlds inside `GameRuntime`.
  3. Route rendering, Hierarchy, Inspector, and physics ticks to `runtime.scene_mut()` while active, leaving `WindowRunner::scene` untouched in memory; `stop()` drops all runtime state and restores the untouched editor scene and pre-Play selection.
- **Consequences:** Users can freely test gameplay, move/delete objects, and inspect live physics during Play Mode knowing every runtime change cleanly reverts upon Stop, while Edit Mode stays calm and deterministic for gizmo/Inspector editing.

---

## ADR-018: Versioned RON `rustforge.ron` Project Manifest & Multi-Scene Layout (Milestone 14)

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 14 requires safe, versionable project manifests, project/build settings, scene creation/switching, and organized per-project asset folders.
- **Decision:**
  1. Implement `ProjectManifest` (`PROJECT_FORMAT_VERSION = 1`) serialized to `rustforge.ron` containing `ProjectSettings` (window, default workspace, startup scene, vsync, audio), `BuildSettings` (executable name, output directory, target platform, release flag), and `scenes: Vec<String>`.
  2. Standardize project subdirectories (`scenes/`, `assets/{models,textures,sprites,audio,materials,shaders}/`, `builds/`) created automatically by `ProjectManager::create_project`.
  3. Bootstrap `projects/default_project/` automatically on startup if missing so the editor always opens into a valid saveable project while supporting `New Project`, `Open Project`, and `Project Settings & Scenes` modals.
- **Consequences:** All 14 workspace crates are now active, projects persist cleanly across sessions, and `BuildSettings` feeds directly into the Milestone 15 standalone export pipeline.

---

## ADR-019: Standalone `rustforge-player` Binary & Self-Contained Windows Export Bundle (Milestone 15)

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 15 requires an extensible build/export pipeline producing verified standalone desktop executables without claiming support for untested platforms.
- **Decision:**
  1. Add `rustforge-player` as a standalone binary target inside `rustforge-runtime` (zero `egui` or `rustforge-editor` dependency) that resolves `rustforge.ron`, `scenes/`, and `assets/` relative to `std::env::current_exe()`.
  2. Implement `ExportPipeline::export_project` in `rustforge-project` to validate the manifest & startup scene, build `rustforge-player.exe`, rename and package it alongside `rustforge.ron`, `scenes/`, and `assets/`, and record structured `ExportReport` logs.
  3. Gate `TargetPlatform::LinuxX64` with an explicit unsupported-on-Windows error rather than claiming untested support.
- **Consequences:** Exported Windows games run completely independently of the editor or Cargo workspace at full native GPU performance (verified live at `919.9 FPS`–`1011.4 FPS` on Vulkan).

---

## ADR-020: Built-In `FrameProfiler`, In-Place GPU Material Updates, & Cross-Crate Integration Suite (Milestone 16 — `v1.0.0`)

- **Date:** 2026-12-25
- **Status:** Accepted
- **Context:** Milestone 16 requires real CPU/GPU performance profiling, memory/rendering leak elimination, optimized release builds, end-to-end integration test coverage, and a complete `v1.0.0` documentation audit.
- **Decision:**
  1. Implement a zero-dependency 120-frame ring-buffer `FrameProfiler` in `rustforge-core` measuring total, Update/Physics, Editor UI, and GPU Render durations, computing Avg FPS and 1% Low FPS (99th percentile), visualized in a floating `egui` **Performance Profiler** window with a sparkline graph and live GPU/Asset/Audio/Undo resource telemetry.
  2. Add `Renderer3D::update_material()` and update `WindowRunner::sync_entity_gpu` to mutate existing 3D material slots in-place and reuse cached `gpu_textures_2d` + `AssetManager` textures instead of allocating new GPU slots on every Inspector edit.
  3. Add `[profile.release]` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`) to workspace `Cargo.toml` for fast, compact standalone game exports.
  4. Add `crates/rustforge-editor/tests/engine_integration.rs` exercising all 14 workspace crates end-to-end in deterministic CI-safe integration tests.
- **Consequences:** Long interactive Inspector editing sessions run with zero GPU material or texture slot growth, developers can diagnose frame spikes live inside the editor, and the entire 14-crate engine is regression-protected by 94 passing tests.
