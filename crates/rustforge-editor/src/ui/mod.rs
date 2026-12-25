//! Native desktop visual editor UI built with `egui`.
//!
//! Organizes the editor into modular panels:
//! - Main Menu Bar and Toolbar ([`menu_bar`])
//! - Scene Hierarchy Panel with drag-and-drop reparenting ([`hierarchy`])
//! - Entity Inspector Panel ([`inspector`])
//! - Live 2D/3D Scene Viewport with Picking, Gizmos, Grids & FPS Overlay ([`viewport`], [`gizmo`])
//! - Asset Browser (with drag-and-drop placement) and Live Console Panel ([`bottom_panels`])

pub mod console_panel;
pub mod dock;
pub mod gizmo;
pub mod hierarchy;
pub mod icons;
pub mod inspector;
pub mod menu_bar;
pub mod profiler;
pub mod project_hub;
pub mod project_modals;
pub mod project_panel;
pub mod script_editor;
pub mod theme;
pub mod viewport;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui_dock::{DockArea, DockState, Style as DockStyle, TabViewer};
use rustforge_assets::{AssetId, AssetManager};
use rustforge_core::{EngineInfo, FrameProfiler, Vec2, Vec3, WorkspaceMode};
use rustforge_project::{ExportReport, Project, ProjectManager, ProjectSummary, ProjectTemplate};
use rustforge_renderer_2d::Camera2D;
use rustforge_renderer_3d::Camera3D;
use rustforge_scene::{Entity, GameObjectKind, Scene};
use rustforge_script::ScriptPreset;

use crate::asset_packs::{DownloadProgress, StarterPacksStatus};
use crate::history::UndoHistory;
use crate::recent_projects::{RECENT_PROJECTS_PATH, RecentProjects};
pub use dock::{
    DEFAULT_LAYOUT_PATH, EditorTab, default_unity_dock_state, load_dock_layout, save_dock_layout,
};
pub use gizmo::ActiveGizmoDrag;
pub use theme::apply_rustforge_theme;

/// Active scene manipulation tool selected on the editor toolbar (Unity `Q/W/E/R`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTool {
    /// Hand / Pan tool (`Q`): left-drag in viewport pans the active camera.
    Pan,
    /// Translate / move selected objects (`W`).
    Move,
    /// Rotate selected objects (`E`).
    Rotate,
    /// Scale selected objects (`R`).
    Scale,
}

impl EditorTool {
    /// Short display name for toolbar buttons and overlays.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pan => "Pan",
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

/// Active navigation tab inside the Unity/Godot-style startup Project Hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubTab {
    /// Recent / discovered project list.
    Projects,
    /// New project form + 5 playable templates.
    Templates,
    /// Starter asset packs installer & verification (Unity Hub `Installs` style).
    Installs,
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
    /// Whether 3D real-time directional PCF shadow mapping is active.
    pub shadows_3d_enabled: bool,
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
    /// Number of 3D mesh buffers currently resident in `Renderer3D`.
    pub gpu_3d_meshes: usize,
    /// Number of 3D PBR material slots currently allocated in `Renderer3D`.
    pub gpu_3d_materials: usize,
    /// Number of 3D textures currently resident in `Renderer3D`.
    pub gpu_3d_textures: usize,
    /// Number of dynamic 2D textures cached in GPU memory.
    pub gpu_2d_textures_cached: usize,
    /// Number of decoded audio clips cached in `AudioEngine`.
    pub audio_clips_cached: usize,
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
    /// Open the native OS File Explorer ("Choose File") dialog to pick an asset for importing.
    OpenNativeFilePicker,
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
    /// Toggle 3D real-time directional PCF shadow mapping.
    ToggleShadows3D,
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
    /// Permanently delete a RustForge project directory after confirmation.
    DeleteProjectDir(PathBuf),
    /// Open a directory in the OS native file manager (Windows Explorer).
    OpenFolderInExplorer(PathBuf),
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
    /// Execute the standalone game Build & Export pipeline for the active project.
    ExportProjectBuild,
    /// Create a brand-new project using a Unity/Godot-style starter [`ProjectTemplate`].
    CreateProjectFromTemplate {
        /// Display name of the project.
        name: String,
        /// Author / studio name.
        author: String,
        /// Chosen starter template.
        template: ProjectTemplate,
    },
    /// Open a project-relative `.rf` ForgeScript file in the built-in Script Editor.
    OpenScriptInEditor(String),
    /// Save modified `.rf` script source code to disk.
    SaveScriptFile {
        /// Project-relative script path (e.g., `"scripts/player.rf"`).
        rel_path: String,
        /// Updated ForgeScript source code.
        source: String,
    },
    /// Create a new `.rf` script file from a preset and optionally attach it to an entity.
    CreateScriptFile {
        /// Script base name (e.g., `"player_controller"`).
        name: String,
        /// Starter code preset.
        preset: ScriptPreset,
        /// Optional entity to attach the new `ScriptComponent` to.
        attach_to: Option<Entity>,
    },
    /// Focus / frame the active 2D or 3D camera onto the currently selected entity (`F`).
    FocusSelectedEntity,
    /// Reset the dockable Unity workspace layout to default and save it.
    ResetLayout,
    /// Download all required online starter asset packs from GitHub.
    DownloadStarterPacks,
    /// Remove the local starter packs manifest so packs can be re-verified/re-downloaded.
    ResetStarterPacks,
    /// Clear recorded frame samples inside the Performance Profiler.
    ResetProfiler,
}

/// Persistent UI state owned by the editor across frames.
pub struct EditorUiState {
    /// Currently selected entity in Hierarchy / Inspector.
    pub selected_entity: Option<Entity>,
    /// Entity currently being renamed inline in the Hierarchy panel.
    pub renaming_entity: Option<Entity>,
    /// Requests keyboard focus on the inline Hierarchy rename field on the first frame.
    pub rename_just_started: bool,
    /// Dockable Unity-style panel layout state (`egui_dock`).
    pub dock_state: DockState<EditorTab>,
    /// Set to `true` when the dock layout should be persisted to disk.
    pub layout_dirty: bool,
    /// Search query inside the Inspector `+ Add Component` popup.
    pub add_component_search: String,
    /// Optional 1-based line number requested by clicking a Console script error.
    pub script_jump_to_line: Option<usize>,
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
    /// Cached subdirectory listings for the Project folder tree (prevents per-frame disk I/O).
    pub folder_tree_cache: HashMap<PathBuf, Vec<PathBuf>>,
    /// Cached WGSL line counts for Asset Preview (prevents per-frame disk reads).
    pub shader_line_count_cache: HashMap<PathBuf, usize>,
    /// Show the Import Asset modal dialog.
    pub show_import_modal: bool,
    /// Path text input inside the Import Asset modal.
    pub import_source_path: String,
    /// Last import operation feedback `(is_ok, message)`.
    pub import_status: Option<(bool, String)>,
    /// `true` while a native OS File Explorer picker dialog is open on a background thread.
    pub file_picker_active: bool,
    /// Pending project `(name, root_dir)` awaiting confirmation in the Delete Project modal.
    pub pending_delete_project: Option<(String, PathBuf)>,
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
    /// Cached list of discovered projects inside `projects/` (sorted by last opened).
    pub discovered_projects: Vec<ProjectSummary>,
    /// Persisted last-opened timestamps for sorting the Project Hub list.
    pub recent_projects: RecentProjects,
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
    /// Show the Build & Export standalone game modal.
    pub show_export_modal: bool,
    /// Most recent standalone export report & build log output.
    pub last_export_report: Option<ExportReport>,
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
    /// Show the floating Performance Profiler & Resource Telemetry window.
    pub show_profiler_window: bool,
    /// Show the full-window Unity/Godot-style Project Hub & Template Gallery.
    pub show_project_hub: bool,
    /// Active tab inside the Project Hub.
    pub hub_tab: HubTab,
    /// Project Hub search filter.
    pub hub_search: String,
    /// Selected starter template in the Project Hub.
    pub selected_template: ProjectTemplate,
    /// Local verification state of required starter asset packs.
    pub starter_packs: StarterPacksStatus,
    /// Live progress state for an in-flight online starter asset download.
    pub pack_download: DownloadProgress,
    /// `true` when the central editor panel is showing the VS Code-style Script Editor.
    pub script_editor_active: bool,
    /// Fullscreen VS Code-style multi-tab Script Editor workspace state.
    pub script_workspace: script_editor::ScriptEditorState,
    /// Project-relative path of the script currently open in the Script Editor.
    pub active_script_path: Option<String>,
    /// Live editable source code buffer for the open script.
    pub script_editor_buffer: String,
    /// Whether `script_editor_buffer` has unsaved changes.
    pub script_editor_dirty: bool,
    /// Show the quick ForgeScript API reference sidebar inside the Script Editor.
    pub show_script_api_ref: bool,
    /// New script filename field inside the Script Editor sidebar.
    pub new_script_name: String,
    /// Selected starter code preset when creating a new script.
    pub new_script_preset: ScriptPreset,
    /// Whether creating a new script attaches it automatically to `selected_entity`.
    pub attach_new_script_to_selected: bool,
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
            rename_just_started: false,
            dock_state: load_dock_layout(DEFAULT_LAYOUT_PATH),
            layout_dirty: false,
            add_component_search: String::new(),
            script_jump_to_line: None,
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
            folder_tree_cache: HashMap::new(),
            shader_line_count_cache: HashMap::new(),
            show_import_modal: false,
            import_source_path: String::new(),
            import_status: None,
            file_picker_active: false,
            pending_delete_project: None,
            preview_audio_volume: 0.8,
            preview_audio_loop: false,
            show_new_project_modal: false,
            new_project_name: String::new(),
            new_project_author: "RustForge Developer".to_owned(),
            new_project_mode: WorkspaceMode::Mode3D,
            new_project_starter_scene: true,
            show_open_project_modal: false,
            discovered_projects: Vec::new(),
            recent_projects: RecentProjects::load(RECENT_PROJECTS_PATH),
            open_project_path: String::new(),
            show_project_settings_modal: false,
            project_settings_tab: ProjectSettingsTab::SettingsAndBuild,
            new_scene_name: String::new(),
            new_scene_mode: WorkspaceMode::Mode3D,
            project_status: None,
            show_export_modal: false,
            last_export_report: None,
            console_show_info: true,
            console_show_warn: true,
            console_show_error: true,
            console_show_debug: false,
            console_search: String::new(),
            console_auto_scroll: true,
            show_controls_modal: false,
            show_about_modal: false,
            show_profiler_window: false,
            show_project_hub: false,
            hub_tab: HubTab::Projects,
            hub_search: String::new(),
            selected_template: ProjectTemplate::Platformer2D,
            starter_packs: StarterPacksStatus::scan(Path::new(".")),
            pack_download: DownloadProgress::default(),
            script_editor_active: false,
            script_workspace: script_editor::ScriptEditorState::default(),
            active_script_path: None,
            script_editor_buffer: String::new(),
            script_editor_dirty: false,
            show_script_api_ref: true,
            new_script_name: String::new(),
            new_script_preset: ScriptPreset::TopDown2D,
            attach_new_script_to_selected: true,
            viewport_physical_size: (960, 540),
            viewport_hovered: false,
            viewport_focused: false,
            pending_actions: Vec::new(),
        };
        state.refresh_asset_entries();
        state.refresh_discovered_projects();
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
        self.folder_tree_cache.clear();
        self.shader_line_count_cache.clear();
        self.script_workspace.invalidate_file_cache();
    }

    /// Navigates the Asset Browser to `dir` and rescans its entries.
    pub fn set_asset_dir(&mut self, dir: impl Into<PathBuf>) {
        self.asset_dir = dir.into();
        self.refresh_asset_entries();
    }

    /// Discovers projects under `projects/` and sorts them by most recently opened first.
    pub fn refresh_discovered_projects(&mut self) {
        let mut list = ProjectManager::discover_projects("projects");
        self.recent_projects.sort_summaries(&mut list);
        self.discovered_projects = list;
    }

    /// Records `project_dir` as opened now, persists `projects/.rustforge_recent.ron`, and resorts.
    pub fn mark_project_opened(&mut self, project_dir: &Path) {
        self.recent_projects.record_now(project_dir);
        let _ = self.recent_projects.save(RECENT_PROJECTS_PATH);
        self.refresh_discovered_projects();
    }

    /// Removes `project_dir` from recent timestamps, persists, and refreshes the project list.
    pub fn remove_recent_project(&mut self, project_dir: &Path) {
        self.recent_projects.remove(project_dir);
        let _ = self.recent_projects.save(RECENT_PROJECTS_PATH);
        self.refresh_discovered_projects();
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
    profiler: &FrameProfiler,
    camera_2d: &Camera2D,
    camera_3d: &Camera3D,
    viewport_texture: egui::TextureId,
    stats: &ViewportStats,
    info: EngineInfo,
) {
    // 0. Full-window Unity/Godot-style Project Hub & Template Gallery when open
    if ui_state.show_project_hub {
        ui_state.viewport_hovered = false;
        ui_state.viewport_focused = false;
        project_hub::draw_project_hub(ctx, ui_state, project, info);
        return;
    }

    // 0b. Global editor keyboard shortcuts (when no text input is focused)
    handle_editor_shortcuts(ctx, ui_state);

    // 1. Top Main Menu Bar & Toolbar
    menu_bar::draw_menu_and_toolbar(ctx, ui_state, scene, history, stats, info);

    // 2. Bottom Status Bar
    draw_status_bar(ctx, ui_state, scene, history, stats, info);

    // 3. Workspace Content: Fullscreen Script Editor OR Unity-style Dockable Scene Workspace
    if ui_state.script_editor_active {
        ui_state.viewport_hovered = false;
        ui_state.viewport_focused = false;
        script_editor::draw_script_editor_panel(ctx, ui_state, project);
    } else {
        // Reset viewport hover before DockArea renders; Viewport tab sets it true when hovered
        ui_state.viewport_hovered = false;
        ui_state.viewport_focused = false;

        let mut dock_state = std::mem::replace(&mut ui_state.dock_state, DockState::new(Vec::new()));
        let mut dock_style = DockStyle::from_egui(ctx.style().as_ref());
        dock_style.tab_bar.height = theme::ROW_HEIGHT;
        dock_style.tab_bar.fill_tab_bar = true;
        dock_style.tab_bar.bg_fill = theme::BG_BASE;
        dock_style.tab_bar.hline_color = theme::BORDER_SUBTLE;
        dock_style.tab.tab_body.bg_fill = theme::BG_PANEL;
        dock_style.tab.tab_body.stroke = egui::Stroke::new(1.0_f32, theme::BORDER_SUBTLE);
        dock_style.tab.tab_body.inner_margin = egui::Margin::same(theme::SPACE_XS as i8);
        dock_style.tab.active.bg_fill = theme::BG_PANEL;
        dock_style.tab.active.outline_color = theme::BORDER_SUBTLE;
        dock_style.tab.active.text_color = theme::TEXT_BRIGHT;
        dock_style.tab.focused.bg_fill = theme::BG_PANEL;
        dock_style.tab.focused.outline_color = theme::ACCENT_BLUE;
        dock_style.tab.focused.text_color = theme::TEXT_ON_ACCENT;
        dock_style.tab.inactive.bg_fill = theme::BG_BASE;
        dock_style.tab.inactive.text_color = theme::TEXT_MUTED;
        dock_style.tab.hovered.bg_fill = theme::BG_ACTIVE_LINE;
        dock_style.tab.hovered.text_color = theme::TEXT_BRIGHT;
        dock_style.separator.color_idle = theme::BORDER_SUBTLE;
        dock_style.separator.color_hovered = theme::ACCENT_BLUE;
        dock_style.separator.color_dragged = theme::ACCENT_BLUE;

        let mut viewer = EditorTabViewer {
            ctx,
            ui_state,
            scene,
            project,
            asset_manager,
            camera_2d,
            camera_3d,
            viewport_texture,
            stats,
        };
        DockArea::new(&mut dock_state)
            .id(egui::Id::new("rustforge_unity_dock_area"))
            .style(dock_style)
            .show(ctx, &mut viewer);
        ui_state.dock_state = dock_state;
    }

    // 4. Dragged Asset / Hierarchy Floating Preview Pill & Cleanup on Release
    draw_drag_preview(ctx, ui_state, scene);

    // 5. Optional Project, Import Asset, Profiler & Help/About Modal Windows
    project_modals::draw_project_modals(ctx, ui_state, project, &stats.active_scene_rel);
    project_panel::draw_import_modal(ctx, ui_state);
    profiler::draw_profiler_window(ctx, ui_state, profiler, stats, asset_manager, history);
    menu_bar::draw_modals(ctx, ui_state, info);
}

struct EditorTabViewer<'a> {
    ctx: &'a egui::Context,
    ui_state: &'a mut EditorUiState,
    scene: &'a mut Scene,
    project: &'a Project,
    asset_manager: &'a mut AssetManager,
    camera_2d: &'a Camera2D,
    camera_3d: &'a Camera3D,
    viewport_texture: egui::TextureId,
    stats: &'a ViewportStats,
}

impl TabViewer for EditorTabViewer<'_> {
    type Tab = EditorTab;

    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        if *tab == EditorTab::Console {
            let count = rustforge_core::console_logs().len();
            format!("Console ({count})").into()
        } else {
            tab.title().into()
        }
    }

    fn id(&mut self, tab: &mut Self::Tab) -> egui::Id {
        egui::Id::new(("rustforge_tab", *tab))
    }

    fn scroll_bars(&self, _tab: &Self::Tab) -> [bool; 2] {
        [false, false]
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        match tab {
            EditorTab::Hierarchy => {
                hierarchy::draw_hierarchy_contents(ui, self.ui_state, self.scene);
            }
            EditorTab::Viewport => {
                viewport::draw_viewport_contents(
                    self.ctx,
                    ui,
                    self.ui_state,
                    self.scene,
                    self.camera_2d,
                    self.camera_3d,
                    self.viewport_texture,
                    self.stats,
                );
            }
            EditorTab::Inspector => {
                inspector::draw_inspector_contents(ui, self.ui_state, self.scene, self.project);
            }
            EditorTab::Project => {
                project_panel::draw_project_panel(
                    self.ctx,
                    ui,
                    self.ui_state,
                    self.asset_manager,
                    self.project,
                );
            }
            EditorTab::Console => {
                console_panel::draw_console_panel(ui, self.ui_state);
            }
        }
    }
}

fn handle_editor_shortcuts(ctx: &egui::Context, ui_state: &mut EditorUiState) {
    if ctx.wants_keyboard_input() {
        return;
    }
    let in_script = ui_state.script_editor_active;
    ctx.input(|i| {
        let rmb_held = i.pointer.secondary_down();

        // Workspace switching (Ctrl+1 = 2D, Ctrl+2 = 3D, Ctrl+3 = Script)
        if i.modifiers.ctrl && i.key_pressed(egui::Key::Num1) {
            ui_state.script_editor_active = false;
            ui_state.push_action(EditorAction::SetWorkspace(WorkspaceMode::Mode2D));
            return;
        }
        if i.modifiers.ctrl && i.key_pressed(egui::Key::Num2) {
            ui_state.script_editor_active = false;
            ui_state.push_action(EditorAction::SetWorkspace(WorkspaceMode::Mode3D));
            return;
        }
        if i.modifiers.ctrl && i.key_pressed(egui::Key::Num3) {
            ui_state.script_editor_active = true;
            return;
        }

        // Ctrl+P: Play/Stop in 2D/3D workspace; NEVER triggers Play in Script workspace!
        if i.modifiers.ctrl && i.key_pressed(egui::Key::P) {
            if !in_script {
                if ui_state.sim_state == SimulationState::Editing {
                    ui_state.push_action(EditorAction::PlaySimulation);
                } else {
                    ui_state.push_action(EditorAction::StopSimulation);
                }
            }
            return;
        }

        // Ctrl+S: Save Scene when in 2D/3D workspace (Script Editor handles its own Ctrl+S)
        if i.modifiers.ctrl && i.key_pressed(egui::Key::S) && !in_script {
            ui_state.push_action(EditorAction::SaveScene);
            return;
        }

        if in_script {
            return;
        }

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
        } else if i.key_pressed(egui::Key::F2) {
            if let Some(sel) = ui_state.selected_entity {
                ui_state.renaming_entity = Some(sel);
                ui_state.rename_just_started = true;
            }
        } else if i.key_pressed(egui::Key::Delete) {
            if let Some(sel) = ui_state.selected_entity {
                ui_state.push_action(EditorAction::DeleteEntity(sel));
            }
        } else if !rmb_held && !i.modifiers.ctrl && !i.modifiers.alt {
            if i.key_pressed(egui::Key::Q) {
                ui_state.active_tool = EditorTool::Pan;
            } else if i.key_pressed(egui::Key::W) {
                ui_state.active_tool = EditorTool::Move;
            } else if i.key_pressed(egui::Key::E) {
                ui_state.active_tool = EditorTool::Rotate;
            } else if i.key_pressed(egui::Key::R) {
                if i.modifiers.shift {
                    ui_state.push_action(EditorAction::ResetCamera);
                } else {
                    ui_state.active_tool = EditorTool::Scale;
                }
            } else if i.key_pressed(egui::Key::F) {
                ui_state.push_action(EditorAction::FocusSelectedEntity);
            } else if i.key_pressed(egui::Key::G) {
                ui_state.show_grid = !ui_state.show_grid;
            } else if i.key_pressed(egui::Key::X) {
                ui_state.grid_snap_enabled = !ui_state.grid_snap_enabled;
            }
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
                    .fill(theme::OVERLAY_BG)
                    .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT_BLUE))
                    .corner_radius(egui::CornerRadius::same(theme::RADIUS_MD))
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
                    .fill(theme::OVERLAY_BG)
                    .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT_AMBER))
                    .corner_radius(egui::CornerRadius::same(theme::RADIUS_MD))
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
                .fill(theme::BG_BASE)
                .inner_margin(egui::Margin::symmetric(8, 4)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui_state.script_editor_active {
                    let sw = &ui_state.script_workspace;
                    ui.colored_label(theme::ACCENT_BLUE, "[SCRIPT]");
                    ui.separator();
                    ui.label(
                        egui::RichText::new(format!(
                            "Ln {}, Col {}",
                            sw.status_line, sw.status_col
                        ))
                        .monospace()
                        .color(theme::TEXT_BRIGHT),
                    );
                    ui.separator();
                    if sw.status_is_forgescript {
                        if sw.status_errors > 0 {
                            ui.colored_label(
                                theme::ACCENT_RED,
                                format!(
                                    "{} Error(s), {} Warning(s)",
                                    sw.status_errors, sw.status_warnings
                                ),
                            );
                        } else if sw.status_warnings > 0 {
                            ui.colored_label(
                                theme::ACCENT_AMBER,
                                format!("Parse OK • {} Warning(s)", sw.status_warnings),
                            );
                        } else {
                            ui.colored_label(
                                theme::ACCENT_GREEN,
                                format!(
                                    "Parse OK • {} exports, {} fn",
                                    sw.status_exports, sw.status_functions
                                ),
                            );
                        }
                        ui.separator();
                        ui.label(
                            egui::RichText::new("ForgeScript (.rf)  |  Spaces: 4")
                                .color(theme::TEXT_MUTED)
                                .small(),
                        );
                    } else if let Some(rel) = &ui_state.active_script_path {
                        ui.label(
                            egui::RichText::new(format!("{rel}  |  Spaces: 4"))
                                .color(theme::TEXT_MUTED)
                                .small(),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new("No file open")
                                .color(theme::TEXT_MUTED)
                                .small(),
                        );
                    }
                } else {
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
                    if ui.available_width() > 380.0 {
                        ui.separator();
                        ui.label(format!("Scene: {}", scene.name));
                    }
                    if ui.available_width() > 260.0 {
                        ui.separator();
                        ui.label(format!("Entities: {}", stats.entity_count));
                    }
                    if ui.available_width() > 240.0 {
                        ui.separator();
                        ui.label(
                            egui::RichText::new(format!(
                                "Undo: {} | Redo: {}",
                                history.undo_count(),
                                history.redo_count()
                            ))
                            .color(theme::TEXT_MUTED),
                        );
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let right_text = if ui.available_width() > 360.0 {
                        format!(
                            "{} {} | {}",
                            info.name,
                            theme::DISPLAY_VERSION,
                            stats.adapter_name
                        )
                    } else {
                        format!("{} {}", info.name, theme::DISPLAY_VERSION)
                    };
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(right_text)
                                .color(theme::TEXT_MUTED)
                                .small(),
                        )
                        .truncate(),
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
