//! Native desktop visual editor UI built with `egui`.
//!
//! Organizes the editor into modular panels:
//! - Main Menu Bar and Toolbar ([`menu_bar`])
//! - Scene Hierarchy Panel with drag-and-drop reparenting ([`hierarchy`])
//! - Entity Inspector Panel ([`inspector`])
//! - Live 2D/3D Scene Viewport with Picking, Gizmos, Grids & FPS Overlay ([`viewport`], [`gizmo`])
//! - Asset Browser (with drag-and-drop placement) and Live Console Panel ([`bottom_panels`])

pub mod bottom_panels;
pub mod gizmo;
pub mod hierarchy;
pub mod inspector;
pub mod menu_bar;
pub mod project_modals;
pub mod theme;
pub mod viewport;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rustforge_assets::{AssetId, AssetManager};
use rustforge_core::{EngineInfo, Vec2, Vec3, WorkspaceMode};
use rustforge_project::{Project, ProjectManager, ProjectSummary};
use rustforge_renderer_2d::Camera2D;
use rustforge_renderer_3d::Camera3D;
use rustforge_scene::{Entity, GameObjectKind, Scene};

use crate::history::UndoHistory;
pub use gizmo::ActiveGizmoDrag;
pub use theme::apply_rustforge_theme;

/// Active transform manipulation tool selected on the editor toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTool {
    /// Translate / move selected objects.
    Move,
    /// Rotate selected objects.
    Rotate,
    /// Scale selected objects.
    Scale,
}

impl EditorTool {
    /// Short display name for toolbar buttons and overlays.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Move => "Move",
            Self::Rotate => "Rotate",
            Self::Scale => "Scale",
        }
    }
}

/// Active simulation execution state controlled from the editor toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SimulationState {
    /// Standard editing state (animations/physics paused until Play is pressed).
    Editing,
    /// Live simulation running (physics, animations, and preview behaviors stepping).
    Playing,
    /// Simulation paused mid-run with current state preserved.
    Paused,
}

impl SimulationState {
    /// Display badge text for the viewport overlay and status bar.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Editing => "EDIT",
            Self::Playing => "PLAY",
            Self::Paused => "PAUSED",
        }
    }
}

/// Active tab inside the Project Settings modal window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectSettingsTab {
    /// Manifest metadata, window, and build settings.
    SettingsAndBuild,
    /// Project scene list and creation.
    Scenes,
}

/// Active tab inside the bottom dock panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomTab {
    /// Project asset directory browser.
    AssetBrowser,
    /// Live engine log console.
    Console,
}

/// Display layout mode inside the Asset Browser panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetViewMode {
    /// Thumbnail card grid layout.
    Grid,
    /// Compact tabular list layout.
    List,
}

/// Asset type filter inside the Asset Browser panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetFilter {
    /// Show all files and folders.
    All,
    /// 3D models (`.glb`, `.gltf`).
    Models,
    /// Images & textures (`.png`, `.jpg`, `.jpeg`).
    Textures,
    /// Scenes (`.ron`, `.json`).
    Scenes,
    /// Shaders (`.wgsl`).
    Shaders,
    /// Audio clips (`.wav`, `.ogg`, `.mp3`, `.flac`).
    Audio,
}

/// Visibility flags for each editor panel.
#[derive(Debug, Clone, Copy)]
pub struct PanelVisibility {
    /// Left Scene Hierarchy panel.
    pub hierarchy: bool,
    /// Right Entity Inspector panel.
    pub inspector: bool,
    /// Bottom Asset Browser / Console dock.
    pub bottom_dock: bool,
    /// Viewport FPS & render statistics overlay.
    pub stats_overlay: bool,
}

impl Default for PanelVisibility {
    fn default() -> Self {
        Self {
            hierarchy: true,
            inspector: true,
            bottom_dock: true,
            stats_overlay: true,
        }
    }
}

/// Live frame telemetry displayed in the Scene Viewport overlay and status bar.
#[derive(Debug, Clone)]
pub struct ViewportStats {
    /// Smoothed frames per second.
    pub fps: f32,
    /// Current frame delta time in milliseconds.
    pub frame_ms: f32,
    /// Active 2D or 3D workspace.
    pub workspace: WorkspaceMode,
    /// Active GPU adapter name.
    pub adapter_name: String,
    /// Total ECS entities in the active scene.
    pub entity_count: usize,
    /// Rendered 2D sprites last frame.
    pub sprites_2d: usize,
    /// 2D batched draw calls last frame.
    pub draw_calls_2d: usize,
    /// Active 2D tilemap tile count.
    pub tilemap_tiles: usize,
    /// Active Rapier2D rigid body count.
    pub physics_2d_bodies: usize,
    /// Rendered 3D meshes last frame.
    pub meshes_3d: usize,
    /// Rendered 3D triangles last frame.
    pub triangles_3d: usize,
    /// Active Rapier3D rigid body count.
    pub physics_3d_bodies: usize,
    /// Whether 2D dynamic lighting is active.
    pub lighting_2d_enabled: bool,
    /// Whether 2D camera pixel-perfect snapping is active.
    pub pixel_perfect_2d: bool,
    /// Whether 3D camera is orthographic (`true`) or perspective (`false`).
    pub ortho_3d: bool,
    /// Whether 3D procedural skybox is active.
    pub skybox_3d_enabled: bool,
    /// Whether the hardware Kira audio backend is active.
    pub audio_available: bool,
    /// Whether master audio output is currently muted.
    pub audio_muted: bool,
    /// Current linear master volume (`0.0..=1.0`).
    pub audio_volume: f32,
    /// Active project display name.
    pub project_name: String,
    /// Active scene path relative to the project root.
    pub active_scene_rel: String,
}

/// Discovered entry in the Asset Browser panel.
#[derive(Debug, Clone)]
pub struct AssetEntry {
    /// File or directory display name.
    pub name: String,
    /// Relative path from the workspace root.
    pub path: PathBuf,
    /// `true` if this entry is a subdirectory.
    pub is_dir: bool,
    /// Lowercase file extension without leading dot (empty for directories).
    pub extension: String,
    /// File size in bytes (`0` for directories).
    pub size_bytes: u64,
}

/// Decoupled commands emitted by the UI panels and executed by `WindowRunner`.
#[derive(Debug, Clone)]
pub enum EditorAction {
    /// Switch between 2D and 3D workspaces.
    SetWorkspace(WorkspaceMode),
    /// Reset scene to the built-in default 2D+3D sandbox scene.
    NewDefaultScene,
    /// Save the active scene to disk (`projects/default_scene.ron`).
    SaveScene,
    /// Load a scene from disk (`projects/default_scene.ron` or selected `.ron` file).
    LoadScenePath(PathBuf),
    /// Request graceful window close.
    ExitApp,
    /// Undo the last scene edit.
    Undo,
    /// Redo the last undone scene edit.
    Redo,
    /// Capture an Undo snapshot before a continuous UI/gizmo edit.
    PushUndoSnapshot(String),
    /// Create a new GameObject preset (optionally parented under `parent`).
    CreateGameObject {
        /// Object preset kind.
        kind: GameObjectKind,
        /// Optional parent entity.
        parent: Option<Entity>,
    },
    /// Spawn a `.glb` / `.gltf` 3D model from disk at a specified 3D world position.
    SpawnGlbModelAt {
        /// Path to the `.glb`/`.gltf` model file.
        path: PathBuf,
        /// Target 3D spawn position.
        position: Vec3,
    },
    /// Spawn a 2D Sprite entity using a dragged texture asset at a 2D world position.
    SpawnSpriteFromTexture {
        /// Path to the `.png`/`.jpg` texture file.
        path: PathBuf,
        /// Target 2D world position.
        position: Vec2,
    },
    /// Validate and import an external asset file into the project's `assets/` directory.
    ImportAssetFile(PathBuf),
    /// Generate a procedural PNG texture inside `assets/textures/` and register it.
    GenerateSampleTexture(String),
    /// Clear CPU & UI thumbnail asset caches.
    ClearAssetCache,
    /// Duplicate the specified entity.
    DuplicateEntity(Entity),
    /// Delete the specified entity (and its children) from the scene.
    DeleteEntity(Entity),
    /// Reparent `child` beneath `new_parent` (cycle-safe).
    ReparentEntity {
        /// Child entity being moved.
        child: Entity,
        /// Target parent entity.
        new_parent: Entity,
    },
    /// Detach an entity from its parent.
    UnparentEntity(Entity),
    /// Add a component preset to an entity.
    AddComponent {
        /// Target entity.
        entity: Entity,
        /// Component kind identifier (`"sprite2d"`, `"mesh3d"`, `"light"`, `"camera"`).
        kind: &'static str,
    },
    /// Remove a component from an entity.
    RemoveComponent {
        /// Target entity.
        entity: Entity,
        /// Component kind identifier (`"sprite2d"`, `"mesh3d"`, `"light"`, `"camera"`).
        kind: &'static str,
    },
    /// Re-synchronize an entity's GPU sprite/mesh representation after Inspector edits.
    SyncEntityGpu(Entity),
    /// Push a manually edited entity `Transform` back into Rapier2D / Rapier3D physics bodies.
    SyncPhysicsFromEntity(Entity),
    /// Start or resume simulation playback.
    PlaySimulation,
    /// Pause simulation playback.
    PauseSimulation,
    /// Stop simulation and reset dynamic physics objects to their starting poses.
    StopSimulation,
    /// Reset the active camera (2D or 3D).
    ResetCamera,
    /// Toggle 2D dynamic lighting.
    ToggleLighting2D,
    /// Toggle 2D pixel-perfect snapping.
    TogglePixelPerfect2D,
    /// Toggle 3D perspective / orthographic projection.
    ToggleProjection3D,
    /// Toggle 3D procedural skybox.
    ToggleSkybox3D,
    /// Trigger the 2D Slime jump or 3D Physics Sphere bounce impulse.
    TriggerPhysicsImpulse,
    /// Play an audio file through the Kira `AudioEngine`.
    PlayAudioFile {
        /// Relative path to the audio asset.
        path: PathBuf,
        /// Playback volume (`0.0..=1.0`).
        volume: f32,
        /// Whether playback loops.
        looping: bool,
    },
    /// Stop all currently playing audio voices.
    StopAllAudio,
    /// Set master audio volume (`0.0..=1.0`).
    SetMasterVolume(f32),
    /// Toggle master audio mute state.
    SetAudioMuted(bool),
    /// Create a brand-new RustForge project inside `projects/`.
    CreateProject {
        /// Display name of the project.
        name: String,
        /// Author / studio name.
        author: String,
        /// Preferred default workspace mode.
        default_workspace: WorkspaceMode,
        /// Whether to populate `scenes/main.ron` with the default 2D+3D sandbox scene.
        use_starter_scene: bool,
    },
    /// Open an existing RustForge project directory containing `rustforge.ron`.
    OpenProjectDir(PathBuf),
    /// Save the active project manifest (`rustforge.ron`) and active scene.
    SaveProject,
    /// Create a new `.ron` scene inside the active project and open it.
    CreateProjectScene {
        /// New scene display name.
        name: String,
        /// Initial workspace mode for the scene.
        mode: WorkspaceMode,
    },
    /// Open a scene by its project-relative path (e.g., `"scenes/main.ron"`).
    OpenProjectScene(String),
}

/// Persistent UI state owned by the editor across frames.
pub struct EditorUiState {
    /// Currently selected entity in Hierarchy / Inspector.
    pub selected_entity: Option<Entity>,
    /// Entity currently being renamed inline in the Hierarchy panel.
    pub renaming_entity: Option<Entity>,
    /// Active transform tool on the toolbar.
    pub active_tool: EditorTool,
    /// Current Play/Pause/Edit simulation state.
    pub sim_state: SimulationState,
    /// Which panels are visible.
    pub panels: PanelVisibility,
    /// Active bottom dock tab (Asset Browser vs Console).
    pub bottom_tab: BottomTab,
    /// Whether the 2D/3D viewport guide grid is visible.
    pub show_grid: bool,
    /// Whether transform gizmos snap to grid increments.
    pub grid_snap_enabled: bool,
    /// Grid snap increment in 3D world units.
    pub grid_snap_3d: f32,
    /// Grid snap increment in 2D world pixels.
    pub grid_snap_2d: f32,
    /// Active gizmo drag transaction when manipulating an axis handle.
    pub gizmo_drag: Option<ActiveGizmoDrag>,
    /// Asset path currently being dragged from the Asset Browser toward the Viewport.
    pub dragging_asset: Option<PathBuf>,
    /// Entity currently being dragged inside the Hierarchy panel for reparenting.
    pub dragging_hierarchy_entity: Option<Entity>,
    /// Hierarchy search filter string.
    pub hierarchy_search: String,
    /// Current directory displayed in the Asset Browser.
    pub asset_dir: PathBuf,
    /// Cached directory entries for `asset_dir`.
    pub asset_entries: Vec<AssetEntry>,
    /// Asset Browser search string.
    pub asset_search: String,
    /// Asset Browser type filter.
    pub asset_filter: AssetFilter,
    /// Asset Browser layout mode (Grid thumbnails vs List).
    pub asset_view_mode: AssetViewMode,
    /// Currently selected asset path in the Asset Browser preview pane.
    pub selected_asset: Option<PathBuf>,
    /// Cached `egui` texture thumbnails keyed by deterministic [`AssetId`].
    pub thumbnails: HashMap<AssetId, egui::TextureHandle>,
    /// Show the Import Asset modal dialog.
    pub show_import_modal: bool,
    /// Path text input inside the Import Asset modal.
    pub import_source_path: String,
    /// Last import operation feedback `(is_ok, message)`.
    pub import_status: Option<(bool, String)>,
    /// Preview volume slider in Asset Browser for audio clips.
    pub preview_audio_volume: f32,
    /// Preview loop checkbox in Asset Browser for audio clips.
    pub preview_audio_loop: bool,
    /// Show the New Project modal.
    pub show_new_project_modal: bool,
    /// New project name field.
    pub new_project_name: String,
    /// New project author field.
    pub new_project_author: String,
    /// New project default workspace mode.
    pub new_project_mode: WorkspaceMode,
    /// Include starter sandbox scene in newly created projects.
    pub new_project_starter_scene: bool,
    /// Show the Open Project modal.
    pub show_open_project_modal: bool,
    /// Cached list of discovered projects inside `projects/`.
    pub discovered_projects: Vec<ProjectSummary>,
    /// Custom project folder path field in Open Project modal.
    pub open_project_path: String,
    /// Show the Project Settings & Scenes modal.
    pub show_project_settings_modal: bool,
    /// Active tab in Project Settings modal.
    pub project_settings_tab: ProjectSettingsTab,
    /// New scene name input in Project Settings -> Scenes tab.
    pub new_scene_name: String,
    /// New scene workspace mode selector.
    pub new_scene_mode: WorkspaceMode,
    /// Last project operation feedback `(is_ok, message)`.
    pub project_status: Option<(bool, String)>,
    /// Console filter toggles.
    pub console_show_info: bool,
    /// Show warnings in Console.
    pub console_show_warn: bool,
    /// Show errors in Console.
    pub console_show_error: bool,
    /// Show debug logs in Console.
    pub console_show_debug: bool,
    /// Console text filter.
    pub console_search: String,
    /// Auto-scroll Console to newest entries.
    pub console_auto_scroll: bool,
    /// Show the Controls & Shortcuts modal window.
    pub show_controls_modal: bool,
    /// Show the About RustForge Engine modal window.
    pub show_about_modal: bool,
    /// Last computed Scene Viewport physical dimensions `(width, height)`.
    pub viewport_physical_size: (u32, u32),
    /// Whether the mouse pointer is currently hovering the live Scene Viewport.
    pub viewport_hovered: bool,
    /// Whether the Scene Viewport currently has interaction focus.
    pub viewport_focused: bool,
    /// Queued UI actions to be executed after `egui` layout completes.
    pub pending_actions: Vec<EditorAction>,
}

impl Default for EditorUiState {
    fn default() -> Self {
        let asset_dir = PathBuf::from("assets");
        let mut state = Self {
            selected_entity: None,
            renaming_entity: None,
            active_tool: EditorTool::Move,
            sim_state: SimulationState::Editing,
            panels: PanelVisibility::default(),
            bottom_tab: BottomTab::AssetBrowser,
            show_grid: true,
            grid_snap_enabled: false,
            grid_snap_3d: 0.5,
            grid_snap_2d: 24.0,
            gizmo_drag: None,
            dragging_asset: None,
            dragging_hierarchy_entity: None,
            hierarchy_search: String::new(),
            asset_dir,
            asset_entries: Vec::new(),
            asset_search: String::new(),
            asset_filter: AssetFilter::All,
            asset_view_mode: AssetViewMode::Grid,
            selected_asset: None,
            thumbnails: HashMap::new(),
            show_import_modal: false,
            import_source_path: String::new(),
            import_status: None,
            preview_audio_volume: 0.8,
            preview_audio_loop: false,
            show_new_project_modal: false,
            new_project_name: String::new(),
            new_project_author: "RustForge Developer".to_owned(),
            new_project_mode: WorkspaceMode::Mode3D,
            new_project_starter_scene: true,
            show_open_project_modal: false,
            discovered_projects: ProjectManager::discover_projects("projects"),
            open_project_path: String::new(),
            show_project_settings_modal: false,
            project_settings_tab: ProjectSettingsTab::SettingsAndBuild,
            new_scene_name: String::new(),
            new_scene_mode: WorkspaceMode::Mode3D,
            project_status: None,
            console_show_info: true,
            console_show_warn: true,
            console_show_error: true,
            console_show_debug: false,
            console_search: String::new(),
            console_auto_scroll: true,
            show_controls_modal: false,
            show_about_modal: false,
            viewport_physical_size: (960, 540),
            viewport_hovered: false,
            viewport_focused: false,
            pending_actions: Vec::new(),
        };
        state.refresh_asset_entries();
        state
    }
}

impl EditorUiState {
    /// Queues an [`EditorAction`] to be processed by `WindowRunner`.
    pub fn push_action(&mut self, action: EditorAction) {
        self.pending_actions.push(action);
    }

    /// Drains all queued [`EditorAction`]s for execution.
    pub fn drain_actions(&mut self) -> Vec<EditorAction> {
        std::mem::take(&mut self.pending_actions)
    }

    /// Scans `self.asset_dir` on disk and updates `self.asset_entries` (directories first, then sorted files).
    pub fn refresh_asset_entries(&mut self) {
        self.asset_entries = scan_directory(&self.asset_dir);
    }

    /// Navigates the Asset Browser to `dir` and rescans its entries.
    pub fn set_asset_dir(&mut self, dir: impl Into<PathBuf>) {
        self.asset_dir = dir.into();
        self.refresh_asset_entries();
    }
}

/// Reads directory entries cleanly without panicking if a folder does not exist.
#[must_use]
pub fn scan_directory(dir: &Path) -> Vec<AssetEntry> {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for item in read_dir.flatten() {
        let path = item.path();
        let name = item.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let metadata = item.metadata().ok();
        let is_dir = metadata.as_ref().is_some_and(std::fs::Metadata::is_dir);
        let size_bytes = if is_dir {
            0
        } else {
            metadata.as_ref().map_or(0, std::fs::Metadata::len)
        };
        let extension = if is_dir {
            String::new()
        } else {
            path.extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default()
        };
        entries.push(AssetEntry {
            name,
            path,
            is_dir,
            extension,
            size_bytes,
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    entries
}

/// Renders the entire RustForge native visual editor layout and interactions for one frame.
#[allow(clippy::too_many_arguments)]
pub fn draw_editor_ui(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    project: &mut Project,
    asset_manager: &mut AssetManager,
    history: &UndoHistory,
    camera_2d: &Camera2D,
    camera_3d: &Camera3D,
    viewport_texture: egui::TextureId,
    stats: &ViewportStats,
    info: EngineInfo,
) {
    // 0. Global editor keyboard shortcuts (when no text input is focused)
    handle_editor_shortcuts(ctx, ui_state);

    // 1. Top Main Menu Bar & Toolbar
    menu_bar::draw_menu_and_toolbar(ctx, ui_state, scene, history, stats, info);

    // 2. Bottom Status Bar
    draw_status_bar(ctx, ui_state, scene, history, stats, info);

    // 3. Left Scene Hierarchy Panel
    if ui_state.panels.hierarchy {
        hierarchy::draw_hierarchy_panel(ctx, ui_state, scene);
    }

    // 4. Right Entity Inspector Panel
    if ui_state.panels.inspector {
        inspector::draw_inspector_panel(ctx, ui_state, scene);
    }

    // 5. Bottom Asset Browser / Console Panel
    if ui_state.panels.bottom_dock {
        bottom_panels::draw_bottom_dock(ctx, ui_state, asset_manager);
    }

    // 6. Central Live Scene Viewport (fills all remaining space)
    viewport::draw_viewport_panel(
        ctx,
        ui_state,
        scene,
        camera_2d,
        camera_3d,
        viewport_texture,
        stats,
    );

    // 7. Dragged Asset Floating Preview Pill & Cleanup on Release
    draw_drag_preview(ctx, ui_state, scene);

    // 8. Optional Project, Import Asset & Help/About Modal Windows
    project_modals::draw_project_modals(ctx, ui_state, project, &stats.active_scene_rel);
    bottom_panels::draw_import_modal(ctx, ui_state);
    menu_bar::draw_modals(ctx, ui_state, info);
}

fn handle_editor_shortcuts(ctx: &egui::Context, ui_state: &mut EditorUiState) {
    if ctx.wants_keyboard_input() {
        return;
    }
    ctx.input(|i| {
        if i.modifiers.ctrl && i.key_pressed(egui::Key::Z) {
            if i.modifiers.shift {
                ui_state.push_action(EditorAction::Redo);
            } else {
                ui_state.push_action(EditorAction::Undo);
            }
        } else if i.modifiers.ctrl && i.key_pressed(egui::Key::Y) {
            ui_state.push_action(EditorAction::Redo);
        } else if i.modifiers.ctrl && i.key_pressed(egui::Key::D) {
            if let Some(sel) = ui_state.selected_entity {
                ui_state.push_action(EditorAction::DuplicateEntity(sel));
            }
        } else if i.key_pressed(egui::Key::Delete) {
            if let Some(sel) = ui_state.selected_entity {
                ui_state.push_action(EditorAction::DeleteEntity(sel));
            }
        } else if i.key_pressed(egui::Key::Num1) {
            ui_state.active_tool = EditorTool::Move;
        } else if i.key_pressed(egui::Key::Num2) {
            ui_state.active_tool = EditorTool::Rotate;
        } else if i.key_pressed(egui::Key::Num3) {
            ui_state.active_tool = EditorTool::Scale;
        } else if i.key_pressed(egui::Key::F6) {
            if ui_state.sim_state == SimulationState::Editing {
                ui_state.push_action(EditorAction::PlaySimulation);
            } else {
                ui_state.push_action(EditorAction::StopSimulation);
            }
        } else if i.key_pressed(egui::Key::G) {
            ui_state.show_grid = !ui_state.show_grid;
        } else if i.key_pressed(egui::Key::X) {
            ui_state.grid_snap_enabled = !ui_state.grid_snap_enabled;
        }
    });
}

fn draw_drag_preview(ctx: &egui::Context, ui_state: &mut EditorUiState, scene: &Scene) {
    let pointer = ctx.input(|i| i.pointer.hover_pos());
    let released = ctx.input(|i| !i.pointer.primary_down());

    if let (Some(path), Some(pos)) = (&ui_state.dragging_asset, pointer) {
        let name = path
            .file_name()
            .map_or("asset", |n| n.to_str().unwrap_or("asset"));
        egui::Area::new(egui::Id::new("drag_asset_preview"))
            .fixed_pos(pos + egui::vec2(14.0, 14.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgba_unmultiplied(24, 34, 54, 230))
                    .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT_BLUE))
                    .corner_radius(egui::CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!("Drop into Viewport: {name}"))
                                .color(egui::Color32::WHITE)
                                .small(),
                        );
                    });
            });
    }

    if let (Some(entity), Some(pos)) = (ui_state.dragging_hierarchy_entity, pointer) {
        let name = scene
            .world
            .get_component::<rustforge_scene::Name>(entity)
            .map_or_else(|| format!("Entity #{}", entity.id()), |n| n.0.clone());
        egui::Area::new(egui::Id::new("drag_hierarchy_preview"))
            .fixed_pos(pos + egui::vec2(14.0, 14.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgba_unmultiplied(40, 32, 18, 230))
                    .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT_AMBER))
                    .corner_radius(egui::CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!("Reparent: {name}"))
                                .color(egui::Color32::WHITE)
                                .small(),
                        );
                    });
            });
    }

    if released {
        ui_state.dragging_asset = None;
        ui_state.dragging_hierarchy_entity = None;
    }
}

fn draw_status_bar(
    ctx: &egui::Context,
    ui_state: &EditorUiState,
    scene: &Scene,
    history: &UndoHistory,
    stats: &ViewportStats,
    info: EngineInfo,
) {
    egui::TopBottomPanel::bottom("rustforge_status_bar")
        .exact_height(24.0)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(egui::Color32::from_rgb(17, 19, 25))
                .inner_margin(egui::Margin::symmetric(10, 3)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let sim_color = match ui_state.sim_state {
                    SimulationState::Playing => theme::ACCENT_GREEN,
                    SimulationState::Paused => theme::ACCENT_AMBER,
                    SimulationState::Editing => theme::TEXT_MUTED,
                };
                ui.colored_label(sim_color, format!("[{}]", ui_state.sim_state.label()));
                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "{:.0} FPS ({:.2} ms)",
                        stats.fps, stats.frame_ms
                    ))
                    .color(theme::ACCENT_GREEN)
                    .strong(),
                );
                ui.separator();
                ui.label(
                    egui::RichText::new(format!("Project: {}", stats.project_name))
                        .color(theme::ACCENT_AMBER),
                );
                ui.separator();
                ui.label(format!("Scene: {} ({})", scene.name, stats.active_scene_rel));
                ui.separator();
                ui.label(format!("Entities: {}", stats.entity_count));
                ui.separator();
                ui.label(
                    egui::RichText::new(format!(
                        "Undo: {} | Redo: {}",
                        history.undo_count(),
                        history.redo_count()
                    ))
                    .color(theme::TEXT_MUTED),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "{} v{} | {}",
                            info.name, info.version, stats.adapter_name
                        ))
                        .color(theme::TEXT_MUTED)
                        .small(),
                    );
                });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_state_queues_and_drains_actions() {
        let mut state = EditorUiState::default();
        assert!(state.drain_actions().is_empty());

        state.push_action(EditorAction::SaveScene);
        state.push_action(EditorAction::SetWorkspace(WorkspaceMode::Mode2D));
        let drained = state.drain_actions();
        assert_eq!(drained.len(), 2);
        assert!(state.drain_actions().is_empty());
    }

    #[test]
    fn scan_directory_handles_missing_paths_gracefully() {
        let entries = scan_directory(Path::new("nonexistent_dir_12345"));
        assert!(entries.is_empty());
    }
}
