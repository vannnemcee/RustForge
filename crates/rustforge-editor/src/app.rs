//! Native desktop window, shared engine core host, `Scene` hierarchy manager,
//! 2D systems (Tilemap, Rapier2D physics, Sprite Animation, 2D Lighting, Particles),
//! and 2D/3D `wgpu` rendering loop.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Instant;

use rustforge_animation::{
    AnimationClip3D, Keyframe, SkeletalAnimator, Skeleton, SpriteAnimationClip, SpriteAnimator,
    TransformChannel,
};
use rustforge_assets::{AssetId, AssetManager, ImageData, ModelData, SpriteSheet};
use rustforge_audio::{AudioEngine, AudioSourceComponent, ensure_default_sfx_files};
use rustforge_core::{
    Color, CoreError, EngineConfig, EngineInfo, FrameProfiler, FrameSample, Quat, Resources, Time,
    Transform, Vec2, Vec3, WorkspaceMode, init_logging,
};
use rustforge_input::{ActionMap, InputBinding, InputState, KeyCode, MouseButton};
use rustforge_physics_2d::{Collider2D, PhysicsWorld2D, RigidBody2D};
use rustforge_physics_3d::{Collider3D, PhysicsWorld3D, RigidBody3D};
use rustforge_project::{
    ExportOptions, ExportPipeline, Project, ProjectManager, ProjectManifest, sanitize_slug,
};
use rustforge_renderer::wgpu::SurfaceError;
use rustforge_renderer::{ClearColor, GpuContext, RendererError, ViewportTarget};
use rustforge_renderer_2d::{
    Camera2D, Lighting2D, ParticleEmitter2D, PointLight2D, Renderer2D, Sprite, TextureFilter,
    TextureHandle, TileCell, Tilemap2D,
};
use rustforge_renderer_3d::{
    Camera3D, Material3D, MeshData, MeshHandle, MeshRenderer3D, Renderer3D, SceneLighting,
    Texture3DHandle,
};
use rustforge_runtime::{GameRuntime, RuntimeInput, RuntimeState};
use rustforge_scene::{
    Active, CameraComponent, Entity, GameObjectKind, GlobalTransform, LightComponent,
    MeshComponent3D, Name, Primitive3D, Scene, SceneDocument, ScriptComponent, SpriteComponent2D,
    Tag, World,
};
use rustforge_script::{ScriptCommand, ScriptPreset, script_preset_source};
use thiserror::Error;
use tracing::{debug, error, info, warn};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::error::EventLoopError;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::asset_packs::{
    DownloadEvent, OFFICIAL_ASSETS_BASE_URL, StarterPacksStatus, reset_starter_packs_manifest,
    spawn_starter_packs_download, total_starter_file_count,
};
use crate::cli::LaunchOptions;
use crate::file_dialog::{open_directory_in_file_manager, spawn_asset_file_picker};
use crate::history::UndoHistory;
use crate::input_bridge::handle_window_input_event;
use crate::ui::{
    DEFAULT_LAYOUT_PATH, EditorAction, EditorTool, EditorUiState, SimulationState, ViewportStats,
    apply_rustforge_theme, default_unity_dock_state, draw_editor_ui, save_dock_layout,
};

const ACTION_EXIT: &str = "editor.exit";
const ACTION_SAVE_SCENE: &str = "scene.save";
const ACTION_LOAD_SCENE: &str = "scene.load";
const ACTION_JUMP_2D: &str = "physics2d.jump";
const ACTION_TOGGLE_LIGHTING_2D: &str = "renderer2d.toggle_lighting";
const ACTION_TOGGLE_SKYBOX_3D: &str = "renderer3d.toggle_skybox";
const ACTION_TOGGLE_PIXEL_PERFECT: &str = "camera2d.toggle_pixel_perfect";
const ACTION_TOGGLE_PROJECTION_3D: &str = "camera3d.toggle_projection";

const DEFAULT_SPRITE_SHEET_PATH: &str = "assets/sprites/default_sheet.png";
const DEFAULT_GLB_MODEL_PATH: &str = "assets/models/pyramid.glb";
const BACKDROP_TEXTURE_TOKEN: &str = "builtin://checkerboard_2d";
const PHYSICS_2D_PIXELS_PER_METER: f32 = 64.0;
const SLIME_SPAWN_POS: Vec2 = Vec2::new(-80.0, 140.0);
const PHYSICS_BALL_3D_SPAWN: Vec3 = Vec3::new(-1.35, 3.8, 1.85);

/// Simple vertical bobbing + optional spin metadata for 2D preview sprites.
#[derive(Debug, Clone, Copy)]
struct PreviewMotion2D {
    base_position: Vec2,
    bob_amplitude: f32,
    bob_speed: f32,
    phase: f32,
    spin_speed: f32,
}

/// Simple rotation/orbit motion component for 3D preview primitives.
#[derive(Debug, Clone, Copy)]
enum PreviewMotion3D {
    Spin {
        base_position: Vec3,
        yaw_speed: f32,
        pitch_speed: f32,
    },
    Orbit {
        center: Vec3,
        radius: f32,
        speed: f32,
        phase: f32,
    },
}

/// Cached GPU handles for built-in 2D textures and 3D primitive meshes used when hydrating scenes.
#[derive(Debug, Clone, Copy)]
struct BuiltinGpuAssets {
    backdrop_2d: TextureHandle,
    sheet_2d: TextureHandle,
    tileset_2d: TextureHandle,
    white_2d: TextureHandle,
    cube_3d: MeshHandle,
    sphere_3d: MeshHandle,
    plane_3d: MeshHandle,
    cylinder_3d: MeshHandle,
    capsule_3d: MeshHandle,
    glb_pyramid_3d: Option<MeshHandle>,
    pbr_panel_tex_3d: Texture3DHandle,
}

/// Errors returned during editor startup, CLI parsing, windowing, or GPU rendering.
#[derive(Debug, Error)]
pub enum EditorError {
    /// Core configuration or logging initialization failure.
    #[error(transparent)]
    Core(#[from] CoreError),

    /// GPU initialization or rendering failure.
    #[error(transparent)]
    Renderer(#[from] RendererError),

    /// Native `winit` event loop error.
    #[error("window event loop error: {0}")]
    EventLoop(#[from] EventLoopError),

    /// A CLI flag expected a following value that was not supplied.
    #[error("missing value for CLI flag '{0}' (run with --help for usage)")]
    MissingFlagValue(String),

    /// A CLI flag received a syntactically or semantically invalid value.
    #[error("invalid value '{value}' for CLI flag '{flag}' (run with --help for usage)")]
    InvalidFlagValue {
        /// CLI flag name.
        flag: String,
        /// Supplied raw value.
        value: String,
    },

    /// An unrecognized CLI argument was supplied.
    #[error("unknown CLI argument '{0}' (run with --help for usage)")]
    UnknownArgument(String),
}

impl PartialEq for EditorError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Core(a), Self::Core(b)) => a == b,
            (Self::MissingFlagValue(a), Self::MissingFlagValue(b)) => a == b,
            (
                Self::InvalidFlagValue { flag: f1, value: v1 },
                Self::InvalidFlagValue { flag: f2, value: v2 },
            ) => f1 == f2 && v1 == v2,
            (Self::UnknownArgument(a), Self::UnknownArgument(b)) => a == b,
            _ => false,
        }
    }
}

/// Selects the default viewport clear color for a given [`WorkspaceMode`].
#[must_use]
pub const fn clear_color_for_workspace(mode: WorkspaceMode) -> ClearColor {
    match mode {
        WorkspaceMode::Mode2D => ClearColor::EDITOR_DARK_2D,
        WorkspaceMode::Mode3D => ClearColor::EDITOR_DARK_3D,
    }
}

/// Formats the native OS window title bar for the active editor state, consistently
/// displaying `v1.1.0 Alpha` and reflecting Hub, Script Editor, 2D, or 3D mode.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn format_editor_window_title(
    app_title: &str,
    workspace: WorkspaceMode,
    show_project_hub: bool,
    script_editor_active: bool,
    active_script_path: Option<&str>,
    script_editor_dirty: bool,
    lighting_2d_enabled: bool,
    pixel_perfect_2d: bool,
    ortho_3d: bool,
    skybox_3d_enabled: bool,
) -> String {
    let ver = crate::ui::theme::DISPLAY_VERSION;
    if show_project_hub {
        return format!("{app_title} {ver} — Project Hub");
    }
    if script_editor_active {
        return match active_script_path {
            Some(path) => {
                let dirty = if script_editor_dirty { "*" } else { "" };
                format!("{app_title} {ver} — Script Editor ({path}{dirty})")
            }
            None => format!("{app_title} {ver} — Script Editor"),
        };
    }
    match workspace {
        WorkspaceMode::Mode2D => {
            let light = if lighting_2d_enabled { "Lit" } else { "Unlit" };
            let snap = if pixel_perfect_2d {
                " | Pixel-Perfect"
            } else {
                ""
            };
            format!("{app_title} {ver} — 2D Workspace [{light}{snap}]")
        }
        WorkspaceMode::Mode3D => {
            let proj = if ortho_3d { "Ortho" } else { "Persp" };
            let sky = if skybox_3d_enabled { "Skybox" } else { "FlatBG" };
            format!("{app_title} {ver} — 3D Workspace [{proj} | {sky}]")
        }
    }
}

/// Builds the default editor [`ActionMap`] bindings (non-conflicting with Unity `Q/W/E/R/F/F2`).
#[must_use]
pub fn default_editor_actions() -> ActionMap {
    let mut actions = ActionMap::new();
    actions.bind(ACTION_SAVE_SCENE, InputBinding::Key(KeyCode::F5));
    actions.bind(ACTION_LOAD_SCENE, InputBinding::Key(KeyCode::F9));
    actions.bind(ACTION_JUMP_2D, InputBinding::Key(KeyCode::Space));
    actions.bind(ACTION_TOGGLE_LIGHTING_2D, InputBinding::Key(KeyCode::L));
    actions.bind(ACTION_TOGGLE_SKYBOX_3D, InputBinding::Key(KeyCode::B));
    actions.bind(ACTION_EXIT, InputBinding::Key(KeyCode::Escape));
    actions.bind(ACTION_TOGGLE_PIXEL_PERFECT, InputBinding::Key(KeyCode::P));
    actions.bind(ACTION_TOGGLE_PROJECTION_3D, InputBinding::Key(KeyCode::O));
    actions
}

/// Creates the initial bootstrap [`World`] with a default editor camera entity.
#[must_use]
pub fn create_bootstrap_world() -> World {
    let mut scene = Scene::new("Bootstrap", WorkspaceMode::Mode3D);
    let _ = scene.create_object("Main Camera", GameObjectKind::Camera3D);
    scene.update_global_transforms();
    scene.world
}

/// Builds a default platformer [`Tilemap2D`] with solid ground floor, raised ledges,
/// and non-collidable background accent pillars.
#[must_use]
pub fn create_default_2d_tilemap() -> Tilemap2D {
    let mut tilemap = Tilemap2D::new("2D Sandbox Level", Vec2::splat(48.0));
    let decor = tilemap.add_layer("Decor", 0, false);
    let ground = tilemap.add_layer("Ground", 1, true);

    // Main ground floor from col -7..=7 at row -4
    for col in -7..=7 {
        let tile_idx = if (col + 7) % 2 == 0 { 0 } else { 1 };
        tilemap.paint_tile(ground, col, -4, TileCell::new(tile_idx, true));
    }
    // Left raised platform
    for col in -5..=-2 {
        tilemap.paint_tile(ground, col, -1, TileCell::new(2, true));
    }
    // Right raised platform
    for col in 2..=5 {
        tilemap.paint_tile(ground, col, 0, TileCell::new(2, true));
    }
    // Side walls to keep physics bodies inside the arena
    for row in -3..=3 {
        tilemap.paint_tile(ground, -7, row, TileCell::new(3, true));
        tilemap.paint_tile(ground, 7, row, TileCell::new(3, true));
    }
    // Decorative background pillars (non-collidable)
    for row in -3..=-1 {
        tilemap.paint_tile(
            decor,
            0,
            row,
            TileCell::new(3, false).with_tint(Color::rgba(0.65, 0.70, 0.85, 0.45)),
        );
    }

    tilemap
}

/// Generates a crisp `64x64` (`2x2` grid of `32x32` stone/grass/brick tiles) procedural tileset.
#[must_use]
fn create_default_tileset_image() -> ImageData {
    let width = 64u32;
    let height = 64u32;
    let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];

    let mut set_px = |x: u32, y: u32, rgba: [u8; 4]| {
        if x < width && y < height {
            let idx = ((y * width + x) as usize) * 4;
            pixels[idx..idx + 4].copy_from_slice(&rgba);
        }
    };

    for tile_row in 0..2u32 {
        for tile_col in 0..2u32 {
            let ox = tile_col * 32;
            let oy = tile_row * 32;
            let tile_id = tile_row * 2 + tile_col;
            for y in 0..32u32 {
                for x in 0..32u32 {
                    let border = x == 0 || y == 0 || x == 31 || y == 31;
                    let rgba = match tile_id {
                        0 | 1 => {
                            // Grass-topped slate ground block
                            if y < 6 {
                                if border {
                                    [35, 110, 65, 255]
                                } else if (x + y + tile_id) % 5 == 0 {
                                    [95, 215, 125, 255]
                                } else {
                                    [65, 180, 98, 255]
                                }
                            } else if border {
                                [40, 44, 58, 255]
                            } else if ((x / 8) + (y / 8)) % 2 == 0 {
                                [78, 86, 108, 255]
                            } else {
                                [66, 74, 94, 255]
                            }
                        }
                        2 => {
                            // Floating amber-wood platform block
                            if border {
                                [105, 62, 28, 255]
                            } else if y < 4 {
                                [230, 172, 92, 255]
                            } else if y % 8 == 0 {
                                [140, 88, 42, 255]
                            } else {
                                [186, 126, 62, 255]
                            }
                        }
                        _ => {
                            // Steel-blue wall brick
                            let mortar = y % 8 == 0 || (x + (y / 8) * 8) % 16 == 0;
                            if border || mortar {
                                [36, 44, 62, 255]
                            } else {
                                [88, 104, 134, 255]
                            }
                        }
                    };
                    set_px(ox + x, oy + y, rgba);
                }
            }
        }
    }

    ImageData::from_rgba8(width, height, pixels).expect("valid 64x64 tileset")
}

/// Builds the default RustForge hybrid 2D + 3D [`Scene`] containing serializable
/// 2D sprite components, 3D primitive mesh components, lights, and a live parent-child
/// transform hierarchy.
#[must_use]
pub fn create_default_editor_scene(mode: WorkspaceMode) -> Scene {
    let mut scene = Scene::new("Default Workspace Scene", mode);

    // Primary camera & studio directional light
    let _camera = scene.create_object("Main Camera", GameObjectKind::Camera3D);
    let _sun = scene.create_object("Key Directional Light", GameObjectKind::DirectionalLight3D);

    // --- 2D Scene Entities ---
    let backdrop = scene.create_object("2D Backdrop Grid", GameObjectKind::Sprite2D);
    scene.world.insert_component(
        backdrop,
        SpriteComponent2D {
            texture_asset: Some(BACKDROP_TEXTURE_TOKEN.to_owned()),
            size: Vec2::new(768.0, 480.0),
            color: Color::rgba(1.0, 1.0, 1.0, 0.90),
            sorting_layer: -1,
            z_order: 0,
            ..SpriteComponent2D::default()
        },
    );

    let sheet = SpriteSheet::from_grid(64, 64, 2, 2).expect("64x64 2x2 sheet is valid");

    // Animated sprite cycling through all 4 sprite-sheet frames
    let animated = scene.create_object("Animated Relic", GameObjectKind::Sprite2D);
    scene
        .world
        .insert_component(animated, Transform::from_xy(175.0, 72.0));
    scene.world.insert_component(
        animated,
        SpriteComponent2D {
            texture_asset: Some(DEFAULT_SPRITE_SHEET_PATH.to_owned()),
            size: Vec2::splat(72.0),
            uv_rect: sheet.uv_rect(0).expect("tile 0"),
            sorting_layer: 2,
            z_order: 0,
            ..SpriteComponent2D::default()
        },
    );

    // Physics-simulated Slime character controlled by Rapier2D (+ Space to jump!)
    let slime = scene.create_object("Physics Slime", GameObjectKind::Sprite2D);
    scene
        .world
        .insert_component(slime, Tag::new("PhysicsSlime2D"));
    scene
        .world
        .insert_component(slime, Transform::from_xy(SLIME_SPAWN_POS.x, SLIME_SPAWN_POS.y));
    scene.world.insert_component(
        slime,
        SpriteComponent2D {
            texture_asset: Some(DEFAULT_SPRITE_SHEET_PATH.to_owned()),
            size: Vec2::splat(64.0),
            uv_rect: sheet.uv_rect(2).expect("slime tile"),
            sorting_layer: 2,
            z_order: 2,
            ..SpriteComponent2D::default()
        },
    );

    // Floating collectible crystal
    let crystal = scene.create_object("Crystal Sprite", GameObjectKind::Sprite2D);
    scene
        .world
        .insert_component(crystal, Transform::from_xy(-170.0, 48.0));
    scene.world.insert_component(
        crystal,
        SpriteComponent2D {
            texture_asset: Some(DEFAULT_SPRITE_SHEET_PATH.to_owned()),
            size: Vec2::splat(64.0),
            uv_rect: sheet.uv_rect(0).expect("crystal tile"),
            sorting_layer: 2,
            z_order: 1,
            ..SpriteComponent2D::default()
        },
    );

    // Semi-transparent alpha-blended platform sign glow
    let accent = scene.create_object("Alpha Glow Banner", GameObjectKind::Sprite2D);
    scene
        .world
        .insert_component(accent, Transform::from_xy(0.0, 155.0));
    scene.world.insert_component(
        accent,
        SpriteComponent2D {
            size: Vec2::new(260.0, 26.0),
            color: Color::rgba(0.22, 0.78, 0.96, 0.35),
            sorting_layer: 2,
            z_order: 3,
            ..SpriteComponent2D::default()
        },
    );

    // --- 3D Scene Entities ---
    let floor = scene.create_object("Ground Plane", GameObjectKind::Plane3D);
    scene.world.insert_component(
        floor,
        MeshComponent3D {
            primitive: Some(Primitive3D::Plane),
            model_asset: None,
            base_color: Color::rgb(0.24, 0.27, 0.34),
            roughness: 0.88,
            metallic: 0.0,
            visible: true,
        },
    );

    let cube = scene.create_object("Forge Cube", GameObjectKind::Cube3D);
    scene
        .world
        .insert_component(cube, Transform::from_xyz(0.0, 1.05, 0.0));
    scene.world.insert_component(
        cube,
        MeshComponent3D {
            primitive: Some(Primitive3D::Cube),
            model_asset: None,
            base_color: Color::rgb(0.92, 0.42, 0.16),
            roughness: 0.32,
            metallic: 0.25,
            visible: true,
        },
    );

    let cylinder = scene.create_object("Emerald Cylinder", GameObjectKind::Cylinder3D);
    scene
        .world
        .insert_component(cylinder, Transform::from_xyz(-2.3, 0.75, -0.6));
    scene.world.insert_component(
        cylinder,
        MeshComponent3D {
            primitive: Some(Primitive3D::Cylinder),
            model_asset: None,
            base_color: Color::rgb(0.22, 0.78, 0.48),
            roughness: 0.42,
            metallic: 0.10,
            visible: true,
        },
    );

    let capsule = scene.create_object("Violet Capsule", GameObjectKind::Capsule3D);
    scene
        .world
        .insert_component(capsule, Transform::from_xyz(2.3, 0.90, -0.5));
    scene.world.insert_component(
        capsule,
        MeshComponent3D {
            primitive: Some(Primitive3D::Capsule),
            model_asset: None,
            base_color: Color::rgb(0.66, 0.45, 0.96),
            roughness: 0.28,
            metallic: 0.85,
            visible: true,
        },
    );

    let sphere = scene.create_object("Cyan Sphere", GameObjectKind::Sphere3D);
    scene
        .world
        .insert_component(sphere, Transform::from_xyz(0.0, 0.95, 2.2));
    scene.world.insert_component(
        sphere,
        MeshComponent3D {
            primitive: Some(Primitive3D::Sphere),
            model_asset: None,
            base_color: Color::rgb(0.25, 0.82, 0.96),
            roughness: 0.18,
            metallic: 0.85,
            visible: true,
        },
    );

    let moon = scene.create_object("Satellite Moon", GameObjectKind::Sphere3D);
    scene.world.insert_component(
        moon,
        Transform::from_xyz(1.15, 0.35, 0.0).with_scale(Vec3::splat(0.32)),
    );
    scene.world.insert_component(
        moon,
        MeshComponent3D {
            primitive: Some(Primitive3D::Sphere),
            model_asset: None,
            base_color: Color::rgb(0.98, 0.86, 0.42),
            roughness: 0.25,
            metallic: 0.65,
            visible: true,
        },
    );
    let _ = scene.set_parent(moon, sphere);

    // Dynamic Rapier3D physics sphere (press Space in 3D Workspace to bounce!)
    let phys_ball = scene.create_object("Physics 3D Sphere", GameObjectKind::Sphere3D);
    scene
        .world
        .insert_component(phys_ball, Tag::new("PhysicsBall3D"));
    scene.world.insert_component(
        phys_ball,
        Transform::from_translation(PHYSICS_BALL_3D_SPAWN).with_scale(Vec3::splat(0.72)),
    );
    scene.world.insert_component(
        phys_ball,
        MeshComponent3D {
            primitive: Some(Primitive3D::Sphere),
            model_asset: None,
            base_color: Color::rgb(0.95, 0.24, 0.34),
            roughness: 0.20,
            metallic: 0.55,
            visible: true,
        },
    );

    // Imported GLB 3D model entity (`assets/models/pyramid.glb`)
    let glb_pyramid = scene.create_empty("GLB Golden Pyramid");
    scene
        .world
        .insert_component(glb_pyramid, Transform::from_xyz(1.85, 0.0, 1.85));
    scene.world.insert_component(
        glb_pyramid,
        MeshComponent3D {
            primitive: None,
            model_asset: Some(DEFAULT_GLB_MODEL_PATH.to_owned()),
            base_color: Color::rgb(0.96, 0.78, 0.28),
            roughness: 0.24,
            metallic: 0.85,
            visible: true,
        },
    );

    let point_light = scene.create_object("Point Light", GameObjectKind::PointLight3D);
    scene
        .world
        .insert_component(point_light, Tag::new("PointLightMarker"));
    scene.world.insert_component(
        point_light,
        Transform::from_xyz(3.2, 2.4, 0.0).with_scale(Vec3::splat(0.24)),
    );
    scene.world.insert_component(
        point_light,
        MeshComponent3D {
            primitive: Some(Primitive3D::Sphere),
            model_asset: None,
            base_color: Color::rgb(0.55, 0.92, 1.0),
            roughness: 0.10,
            metallic: 0.0,
            visible: true,
        },
    );

    scene.update_global_transforms();
    scene
}

fn attach_preview_behaviors(scene: &mut Scene) {
    let named: Vec<_> = scene
        .world
        .query::<Name>()
        .into_iter()
        .map(|(e, n)| (e, n.0.clone()))
        .collect();

    for (entity, name) in named {
        match name.as_str() {
            "Crystal Sprite" => {
                scene.world.insert_component(
                    entity,
                    PreviewMotion2D {
                        base_position: Vec2::new(-170.0, 48.0),
                        bob_amplitude: 10.0,
                        bob_speed: 2.5,
                        phase: 0.0,
                        spin_speed: 0.35,
                    },
                );
            }
            "Animated Relic" => {
                let mut animator = SpriteAnimator::new();
                animator.add_clip(SpriteAnimationClip::new(
                    "cycle",
                    vec![0, 1, 2, 3],
                    3.0,
                    true,
                ));
                animator.add_clip(SpriteAnimationClip::new(
                    "fast_spin",
                    vec![0, 1, 2, 3],
                    9.0,
                    true,
                ));
                animator.add_clip(SpriteAnimationClip::new(
                    "crystal_pulse",
                    vec![0, 3],
                    2.0,
                    true,
                ));
                scene.world.insert_component(entity, animator);
            }
            "Physics Slime" => {
                scene.world.insert_component(
                    entity,
                    AudioSourceComponent {
                        clip_path: "assets/audio/jump.wav".to_owned(),
                        volume: 0.75,
                        looping: false,
                        play_on_start: false,
                    },
                );
            }
            "Physics 3D Sphere" => {
                scene.world.insert_component(
                    entity,
                    AudioSourceComponent {
                        clip_path: "assets/audio/bounce.wav".to_owned(),
                        volume: 0.75,
                        looping: false,
                        play_on_start: false,
                    },
                );
            }
            "GLB Golden Pyramid" => {
                let mut skeleton = Skeleton::new();
                let root = skeleton.add_joint(
                    "PyramidRoot",
                    None,
                    Transform::from_xyz(1.85, 0.0, 1.85),
                );
                let _tip = skeleton.add_joint("ApexTip", Some(root), Transform::from_xyz(0.0, 1.2, 0.0));

                let mut float_clip = AnimationClip3D::new("FloatWave", 2.4, true);
                float_clip.channels.push(TransformChannel {
                    joint_index: root,
                    translations: vec![
                        Keyframe::new(0.0, Vec3::new(1.85, 0.0, 1.85)),
                        Keyframe::new(1.2, Vec3::new(1.85, 0.42, 1.85)),
                        Keyframe::new(2.4, Vec3::new(1.85, 0.0, 1.85)),
                    ],
                    rotations: vec![
                        Keyframe::new(0.0, Quat::IDENTITY),
                        Keyframe::new(1.2, Quat::from_rotation_y(std::f32::consts::PI)),
                        Keyframe::new(2.4, Quat::from_rotation_y(std::f32::consts::TAU)),
                    ],
                    scales: Vec::new(),
                });

                let mut bounce_clip = AnimationClip3D::new("BounceNod", 1.2, true);
                bounce_clip.channels.push(TransformChannel {
                    joint_index: root,
                    translations: vec![
                        Keyframe::new(0.0, Vec3::new(1.85, 0.0, 1.85)),
                        Keyframe::new(0.6, Vec3::new(1.85, 0.25, 1.85)),
                        Keyframe::new(1.2, Vec3::new(1.85, 0.0, 1.85)),
                    ],
                    rotations: vec![
                        Keyframe::new(0.0, Quat::from_rotation_z(-0.18)),
                        Keyframe::new(0.6, Quat::from_rotation_z(0.18)),
                        Keyframe::new(1.2, Quat::from_rotation_z(-0.18)),
                    ],
                    scales: vec![
                        Keyframe::new(0.0, Vec3::new(1.06, 0.94, 1.06)),
                        Keyframe::new(0.6, Vec3::new(0.95, 1.08, 0.95)),
                        Keyframe::new(1.2, Vec3::new(1.06, 0.94, 1.06)),
                    ],
                });

                let mut skel_anim = SkeletalAnimator::new();
                skel_anim.add_clip(float_clip);
                skel_anim.add_clip(bounce_clip);
                scene.world.insert_component(entity, skeleton);
                scene.world.insert_component(entity, skel_anim);
            }
            "Forge Cube" => {
                scene.world.insert_component(
                    entity,
                    PreviewMotion3D::Spin {
                        base_position: Vec3::new(0.0, 1.05, 0.0),
                        yaw_speed: 0.65,
                        pitch_speed: 0.35,
                    },
                );
            }
            "Cyan Sphere" => {
                scene.world.insert_component(
                    entity,
                    PreviewMotion3D::Orbit {
                        center: Vec3::new(0.0, 0.95, 0.0),
                        radius: 2.35,
                        speed: 0.55,
                        phase: 0.0,
                    },
                );
            }
            "Satellite Moon" => {
                scene.world.insert_component(
                    entity,
                    PreviewMotion3D::Orbit {
                        center: Vec3::new(0.0, 0.25, 0.0),
                        radius: 1.15,
                        speed: 2.2,
                        phase: 0.4,
                    },
                );
            }
            "Point Light" => {
                scene.world.insert_component(
                    entity,
                    PreviewMotion3D::Orbit {
                        center: Vec3::new(0.0, 2.4, 0.0),
                        radius: 3.4,
                        speed: -0.75,
                        phase: 1.2,
                    },
                );
            }
            _ => {}
        }
    }
}

/// Top-level RustForge desktop application host.
#[derive(Debug, Clone)]
pub struct EditorApp {
    options: LaunchOptions,
    info: EngineInfo,
}

impl EditorApp {
    /// Validates `options.config` and constructs a new [`EditorApp`].
    ///
    /// # Errors
    ///
    /// Returns [`EditorError::Core`] if configuration validation fails.
    pub fn new(options: LaunchOptions) -> Result<Self, EditorError> {
        options.config.validate()?;
        Ok(Self {
            options,
            info: EngineInfo::current(),
        })
    }

    /// Returns the active [`EngineConfig`].
    #[must_use]
    pub fn config(&self) -> &EngineConfig {
        &self.options.config
    }

    /// Returns the active [`LaunchOptions`].
    #[must_use]
    pub fn options(&self) -> &LaunchOptions {
        &self.options
    }

    /// Returns build metadata for the engine.
    #[must_use]
    pub const fn info(&self) -> EngineInfo {
        self.info
    }

    /// Initializes logging, opens the native `winit` desktop window, initializes `wgpu`,
    /// 2D systems (Tilemap, Rapier2D physics, Sprite Animation, 2D Lighting, Particles),
    /// 3D Renderer, and the active `Scene`, running until closed.
    ///
    /// # Errors
    ///
    /// Returns [`EditorError`] on initialization or rendering failure.
    pub fn run(&self) -> Result<(), EditorError> {
        let installed = init_logging(self.options.config.log_level)?;

        info!(
            engine = self.info.name,
            version = crate::ui::theme::DISPLAY_VERSION,
            os = self.info.target_os,
            arch = self.info.target_arch,
            "Starting RustForge Engine (v1.1.0 Alpha)"
        );
        debug!(
            title = %self.options.config.app_title,
            width = self.options.config.window_width,
            height = self.options.config.window_height,
            workspace = %self.options.config.default_workspace,
            log_level = %self.options.config.log_level,
            max_frames = ?self.options.max_frames,
            subscriber_installed = installed,
            "Loaded validated startup configuration"
        );

        let event_loop = EventLoop::new()?;
        event_loop.set_control_flow(ControlFlow::Poll);

        let mut handler = WindowRunner::new(self.options.clone(), self.info);
        event_loop.run_app(&mut handler)?;

        if let Some(fatal_error) = handler.fatal_error {
            return Err(fatal_error);
        }

        // Automatically persist dock layout on clean shutdown (only during interactive runs)
        if self.options.max_frames.is_none() {
            let _ = save_dock_layout(&handler.ui_state.dock_state, DEFAULT_LAYOUT_PATH);
        }

        let elapsed_secs = handler
            .resources
            .get::<Time>()
            .map_or(0.0, Time::elapsed_seconds);
        let fps = handler.resources.get::<Time>().map_or(0.0, Time::fps);
        let stats_2d = handler.renderer_2d.as_ref().map(Renderer2D::last_stats);
        let stats_3d = handler.renderer_3d.as_ref().map(Renderer3D::last_stats);
        let prof = handler.profiler.summary();

        info!(
            frames_rendered = handler.frames_rendered,
            fixed_ticks = handler.fixed_ticks,
            elapsed_secs = format_args!("{elapsed_secs:.3}"),
            avg_fps = format_args!("{fps:.1}"),
            avg_frame_ms = format_args!("{:.2}", prof.avg_frame_ms),
            one_percent_low_fps = format_args!("{:.1}", prof.one_percent_low_fps),
            scene = %handler.scene.name,
            entities = handler.scene.entity_count(),
            tilemap_tiles = handler.tilemap_2d.total_tile_count(),
            physics_2d_bodies = handler.physics_2d.body_count(),
            physics_3d_bodies = handler.physics_3d.body_count(),
            particles_2d = handler.particles_2d.active_count(),
            last_2d_sprites = stats_2d.map_or(0, |s| s.sprite_count),
            last_2d_draw_calls = stats_2d.map_or(0, |s| s.draw_calls),
            last_3d_meshes = stats_3d.map_or(0, |s| s.mesh_count),
            last_3d_triangles = stats_3d.map_or(0, |s| s.triangle_count),
            "Shutting down RustForge Engine cleanly"
        );
        Ok(())
    }
}

struct EguiHost {
    ctx: egui::Context,
    state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    viewport: ViewportTarget,
    viewport_tex_id: egui::TextureId,
}

impl EguiHost {
    fn new(window: &Window, gpu: &GpuContext<'static>) -> Self {
        let ctx = egui::Context::default();
        apply_rustforge_theme(&ctx);

        let max_tex = gpu.device().limits().max_texture_dimension_2d as usize;
        let state = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            None,
            Some(max_tex),
        );

        let mut renderer = egui_wgpu::Renderer::new(gpu.device(), gpu.surface_format(), None, 1, false);
        let (w, h) = gpu.size();
        let viewport = ViewportTarget::new(gpu.device(), gpu.surface_format(), w, h);
        let viewport_tex_id = renderer.register_native_texture(
            gpu.device(),
            viewport.view(),
            rustforge_renderer::wgpu::FilterMode::Linear,
        );

        Self {
            ctx,
            state,
            renderer,
            viewport,
            viewport_tex_id,
        }
    }

    fn sync_viewport_size(&mut self, device: &rustforge_renderer::wgpu::Device, width: u32, height: u32) -> bool {
        if self.viewport.resize(device, width, height) {
            self.renderer.update_egui_texture_from_wgpu_texture(
                device,
                self.viewport.view(),
                rustforge_renderer::wgpu::FilterMode::Linear,
                self.viewport_tex_id,
            );
            true
        } else {
            false
        }
    }
}

/// Cached GPU handles for a loaded glTF/GLB 3D model asset so repeated spawns share GPU buffers.
#[derive(Debug, Clone, Copy)]
struct CachedGpuModel3D {
    mesh: MeshHandle,
    albedo_texture: Option<Texture3DHandle>,
    base_color: Color,
    roughness: f32,
    metallic: f32,
}

struct WindowRunner {
    options: LaunchOptions,
    info: EngineInfo,
    active_workspace: WorkspaceMode,
    window: Option<Arc<Window>>,
    gpu: Option<GpuContext<'static>>,
    egui: Option<EguiHost>,
    ui_state: EditorUiState,
    asset_manager: AssetManager,
    audio: AudioEngine,
    gpu_textures_2d: HashMap<AssetId, TextureHandle>,
    gpu_models_3d: HashMap<AssetId, CachedGpuModel3D>,
    history: UndoHistory,
    profiler: FrameProfiler,
    file_picker_rx: Option<Receiver<Option<PathBuf>>>,
    pack_download_rx: Option<Receiver<DownloadEvent>>,
    renderer_2d: Option<Renderer2D>,
    renderer_3d: Option<Renderer3D>,
    builtin_assets: Option<BuiltinGpuAssets>,
    camera_2d: Camera2D,
    camera_3d: Camera3D,
    saved_editor_camera_3d: Option<Camera3D>,
    lighting_3d: SceneLighting,
    tilemap_2d: Tilemap2D,
    tileset_sheet: SpriteSheet,
    sprite_sheet: SpriteSheet,
    physics_2d: PhysicsWorld2D,
    slime_entity: Option<Entity>,
    physics_3d: PhysicsWorld3D,
    ball_3d_entity: Option<Entity>,
    particles_2d: ParticleEmitter2D,
    lighting_2d_enabled: bool,
    resources: Resources,
    project: Project,
    active_scene_rel: String,
    scene: Scene,
    runtime: GameRuntime,
    sim_elapsed: f32,
    frames_rendered: u64,
    fixed_ticks: u64,
    last_window_title: String,
    fatal_error: Option<EditorError>,
}

impl WindowRunner {
    fn new(options: LaunchOptions, info: EngineInfo) -> Self {
        let active_workspace = options.config.default_workspace;

        let mut resources = Resources::new();
        resources.insert(Time::new());
        resources.insert(InputState::new());
        resources.insert(default_editor_actions());

        let mut scene = create_default_editor_scene(active_workspace);
        attach_preview_behaviors(&mut scene);

        let tilemap_2d = create_default_2d_tilemap();
        let tileset_sheet = SpriteSheet::from_grid(64, 64, 2, 2).expect("valid 2x2 tileset sheet");
        let sprite_sheet = SpriteSheet::from_grid(64, 64, 2, 2).expect("valid 2x2 sprite sheet");

        let mut particles_2d = ParticleEmitter2D::new(Vec2::new(175.0, 56.0));
        particles_2d.emission_rate = 18.0;

        let width = options.config.window_width as f32;
        let height = options.config.window_height as f32;
        let camera_2d = Camera2D::new(width, height);
        let camera_3d = Camera3D {
            aspect_ratio: (width / height.max(1.0)).max(0.01),
            ..Camera3D::default()
        };

        let default_sel_name = match active_workspace {
            WorkspaceMode::Mode2D => "Physics Slime",
            WorkspaceMode::Mode3D => "Forge Cube",
        };
        let mut ui_state = EditorUiState {
            selected_entity: scene
                .world
                .query::<Name>()
                .into_iter()
                .find(|(_, n)| n.as_str() == default_sel_name)
                .map(|(e, _)| e),
            ..EditorUiState::default()
        };

        if let Err(err) = ensure_default_sfx_files("assets/audio") {
            warn!("Could not generate default WAV SFX files: {err}");
        }
        let mut asset_manager = AssetManager::new();
        asset_manager.scan_directory("assets");
        asset_manager.scan_directory("projects");
        let audio = AudioEngine::new();

        let project = ProjectManager::ensure_default_project("projects", active_workspace, &scene)
            .unwrap_or_else(|err| {
                warn!("Could not open/create default project on disk: {err}");
                Project {
                    root_dir: std::path::PathBuf::from("projects/default_project"),
                    manifest: ProjectManifest::new(
                        "Default Project",
                        "RustForge Developer",
                        active_workspace,
                    ),
                }
            });
        let active_scene_rel = project.manifest.settings.startup_scene.clone();
        // Ensure default project always has a sample editable ForgeScript file
        if project.list_script_files().is_empty() {
            let _ = project.save_script(
                "scripts/sample_oscillator.rf",
                script_preset_source(ScriptPreset::Oscillator),
            );
        }
        asset_manager.scan_directory(&project.root_dir);
        ui_state.refresh_discovered_projects();
        // Show the Unity/Godot-style Project Hub on interactive launch (bypass in --max-frames tests)
        ui_state.show_project_hub = options.max_frames.is_none();
        if let Some(first_script) = project.list_script_files().into_iter().next() {
            if let Ok(src) = project.load_script(&first_script) {
                ui_state.active_script_path = Some(first_script);
                ui_state.script_editor_buffer = src;
                ui_state.script_editor_dirty = false;
            }
        }

        let mut runner = Self {
            options,
            info,
            active_workspace,
            window: None,
            gpu: None,
            egui: None,
            ui_state,
            asset_manager,
            audio,
            gpu_textures_2d: HashMap::new(),
            gpu_models_3d: HashMap::new(),
            history: UndoHistory::default(),
            profiler: FrameProfiler::default(),
            file_picker_rx: None,
            pack_download_rx: None,
            renderer_2d: None,
            renderer_3d: None,
            builtin_assets: None,
            camera_2d,
            camera_3d,
            saved_editor_camera_3d: None,
            lighting_3d: SceneLighting::default(),
            tilemap_2d,
            tileset_sheet,
            sprite_sheet,
            physics_2d: PhysicsWorld2D::new(Vec2::new(0.0, -14.0), PHYSICS_2D_PIXELS_PER_METER),
            slime_entity: None,
            physics_3d: PhysicsWorld3D::default(),
            ball_3d_entity: None,
            particles_2d,
            lighting_2d_enabled: true,
            resources,
            project,
            active_scene_rel,
            scene,
            runtime: GameRuntime::new(),
            sim_elapsed: 0.0,
            frames_rendered: 0,
            fixed_ticks: 0,
            last_window_title: String::new(),
            fatal_error: None,
        };
        runner.rebuild_2d_physics_world();
        runner.rebuild_3d_physics_world();
        runner
    }

    fn rebuild_3d_physics_world(&mut self) {
        self.physics_3d = PhysicsWorld3D::default();

        // Static 3D floor collider matching Ground Plane (12x12 at y = 0)
        let floor_id = Entity::from_raw(200_000, 0);
        self.physics_3d.add_entity_body(
            floor_id,
            Vec3::new(0.0, -0.5, 0.0),
            Quat::IDENTITY,
            RigidBody3D::static_body(),
            Collider3D::cuboid(Vec3::new(6.0, 0.5, 6.0)).with_restitution(0.5),
        );

        // Static colliders for Emerald Cylinder & Violet Capsule so dynamic 3D objects bounce off them
        let cyl_id = Entity::from_raw(200_001, 0);
        self.physics_3d.add_entity_body(
            cyl_id,
            Vec3::new(-2.3, 0.75, -0.6),
            Quat::IDENTITY,
            RigidBody3D::static_body(),
            Collider3D::cuboid(Vec3::new(0.55, 0.75, 0.55)),
        );
        let cap_id = Entity::from_raw(200_002, 0);
        self.physics_3d.add_entity_body(
            cap_id,
            Vec3::new(2.3, 0.90, -0.5),
            Quat::IDENTITY,
            RigidBody3D::static_body(),
            Collider3D::capsule_y(0.425, 0.45),
        );

        self.ball_3d_entity = self
            .scene
            .world
            .query::<Tag>()
            .into_iter()
            .find(|(_, tag)| tag.as_str() == "PhysicsBall3D")
            .map(|(e, _)| e);

        if let Some(ball) = self.ball_3d_entity {
            let pos = self
                .scene
                .world
                .get_component::<Transform>(ball)
                .map_or(PHYSICS_BALL_3D_SPAWN, |t| t.translation);
            self.physics_3d.add_entity_body(
                ball,
                pos,
                Quat::IDENTITY,
                RigidBody3D::dynamic(),
                Collider3D::sphere(0.65 * 0.72)
                    .with_restitution(0.72)
                    .with_friction(0.35),
            );
        }
    }

    fn rebuild_2d_physics_world(&mut self) {
        self.physics_2d = PhysicsWorld2D::new(Vec2::new(0.0, -14.0), PHYSICS_2D_PIXELS_PER_METER);

        // Register solid tilemap colliders as static Rapier2D bodies using synthetic tile entity IDs.
        for (idx, (center, half_extents)) in self
            .tilemap_2d
            .solid_tile_colliders()
            .into_iter()
            .enumerate()
        {
            let tile_entity = Entity::from_raw(100_000 + idx as u32, 0);
            self.physics_2d.add_entity_body(
                tile_entity,
                center,
                0.0,
                RigidBody2D::static_body(),
                Collider2D::cuboid(half_extents).with_restitution(0.35),
            );
        }

        // Register the Physics Slime ECS entity as a dynamic bouncy Rapier2D circle body.
        self.slime_entity = self
            .scene
            .world
            .query::<Tag>()
            .into_iter()
            .find(|(_, tag)| tag.as_str() == "PhysicsSlime2D")
            .map(|(e, _)| e);

        if let Some(slime) = self.slime_entity {
            let pos = self
                .scene
                .world
                .get_component::<Transform>(slime)
                .map_or(SLIME_SPAWN_POS, |t| Vec2::new(t.translation.x, t.translation.y));

            let mut body = RigidBody2D::dynamic();
            body.lock_rotation = true;
            body.linear_damping = 0.25;
            self.physics_2d.add_entity_body(
                slime,
                pos,
                0.0,
                body,
                Collider2D::circle(24.0).with_restitution(0.55).with_friction(0.4),
            );
        }
    }

    fn formatted_window_title(&self) -> String {
        format_editor_window_title(
            &self.options.config.app_title,
            self.active_workspace,
            self.ui_state.show_project_hub,
            self.ui_state.script_editor_active,
            self.ui_state.active_script_path.as_deref(),
            self.ui_state.script_editor_dirty,
            self.lighting_2d_enabled,
            self.camera_2d.pixel_perfect,
            self.camera_3d.is_orthographic(),
            self.renderer_3d
                .as_ref()
                .is_none_or(Renderer3D::skybox_enabled),
        )
    }

    fn update_window_title(&mut self) {
        let title = self.formatted_window_title();
        if title != self.last_window_title {
            if let Some(window) = self.window.as_ref() {
                window.set_title(&title);
            }
            self.last_window_title = title;
        }
    }

    fn set_workspace_mode(&mut self, mode: WorkspaceMode) {
        if self.active_workspace == mode {
            return;
        }
        self.active_workspace = mode;
        self.scene.mode = mode;

        let clear_color = clear_color_for_workspace(self.active_workspace);
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_clear_color(clear_color);
        }
        self.update_window_title();
        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }

        info!(
            workspace = %self.active_workspace,
            "Switched active workspace mode"
        );
    }

    fn init_renderers_and_scenes(&mut self, gpu: &GpuContext<'static>) {
        let mut renderer_2d = Renderer2D::new(gpu.device(), gpu.queue(), gpu.surface_format());

        let backdrop_img = ImageData::checkerboard(
            128,
            128,
            16,
            [36, 38, 54, 255],
            [28, 30, 44, 255],
        );
        let backdrop_2d = renderer_2d.create_texture(
            gpu.device(),
            gpu.queue(),
            &backdrop_img,
            TextureFilter::Nearest,
            Some("RustForge 2D Checkerboard Backdrop"),
        );

        let tileset_img = create_default_tileset_image();
        let tileset_2d = renderer_2d.create_texture(
            gpu.device(),
            gpu.queue(),
            &tileset_img,
            TextureFilter::Nearest,
            Some("RustForge 2D Default Tileset"),
        );

        let sheet_path = Path::new(DEFAULT_SPRITE_SHEET_PATH);
        if !sheet_path.exists() {
            let generated = ImageData::default_sprite_sheet();
            if let Err(err) = generated.save_png(sheet_path) {
                warn!("Could not persist default sprite sheet PNG to disk: {err}");
            }
        }

        let sheet_2d = match renderer_2d.load_texture_from_file(
            gpu.device(),
            gpu.queue(),
            sheet_path,
            TextureFilter::Nearest,
        ) {
            Ok(handle) => {
                info!(path = DEFAULT_SPRITE_SHEET_PATH, "Loaded 2D sprite sheet PNG texture");
                handle
            }
            Err(err) => {
                warn!(
                    path = DEFAULT_SPRITE_SHEET_PATH,
                    "Falling back to in-memory default sprite sheet: {err}"
                );
                let fallback = ImageData::default_sprite_sheet();
                renderer_2d.create_texture(
                    gpu.device(),
                    gpu.queue(),
                    &fallback,
                    TextureFilter::Nearest,
                    Some("RustForge 2D Fallback Sprite Sheet"),
                )
            }
        };
        let white_2d = renderer_2d.white_texture();

        let (width, height) = gpu.size();
        let mut renderer_3d =
            Renderer3D::new(gpu.device(), gpu.queue(), gpu.surface_format(), width, height);

        // Create procedural brushed-panel PBR albedo texture for the hero Forge Cube
        let pbr_panel_img =
            ImageData::checkerboard(64, 64, 16, [255, 248, 240, 255], [208, 198, 190, 255]);
        let pbr_panel_tex_3d = renderer_3d.create_texture(
            gpu.device(),
            gpu.queue(),
            &pbr_panel_img,
            Some("RustForge 3D PBR Panel Texture"),
        );

        // Ensure sample GLB exists on disk and import it via `rustforge-assets::ModelData`
        let glb_path = Path::new(DEFAULT_GLB_MODEL_PATH);
        if !glb_path.exists() {
            let glb_bytes = ModelData::build_sample_pyramid_glb();
            if let Some(parent) = glb_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Err(err) = std::fs::write(glb_path, &glb_bytes) {
                warn!("Could not write sample GLB model to disk: {err}");
            }
        }
        let glb_pyramid_3d = match ModelData::load_from_file(glb_path) {
            Ok(model) => {
                info!(
                    path = DEFAULT_GLB_MODEL_PATH,
                    meshes = model.meshes.len(),
                    materials = model.materials.len(),
                    "Imported 3D GLB model asset"
                );
                model.meshes.first().map(|m| {
                    renderer_3d.create_mesh(
                        gpu.device(),
                        &MeshData::from_imported_mesh(m),
                        Some("Imported GLB Pyramid Mesh"),
                    )
                })
            }
            Err(err) => {
                warn!("Falling back to in-memory GLB pyramid import: {err}");
                let glb_bytes = ModelData::build_sample_pyramid_glb();
                ModelData::load_from_slice("Pyramid", &glb_bytes)
                    .ok()
                    .and_then(|model| {
                        model.meshes.first().map(|m| {
                            renderer_3d.create_mesh(
                                gpu.device(),
                                &MeshData::from_imported_mesh(m),
                                Some("In-Memory GLB Pyramid Mesh"),
                            )
                        })
                    })
            }
        };

        let assets = BuiltinGpuAssets {
            backdrop_2d,
            sheet_2d,
            tileset_2d,
            white_2d,
            cube_3d: renderer_3d.create_mesh(
                gpu.device(),
                &MeshData::cube(1.35),
                Some("RustForge Cube"),
            ),
            sphere_3d: renderer_3d.create_mesh(
                gpu.device(),
                &MeshData::uv_sphere(0.65, 28, 18),
                Some("RustForge Sphere"),
            ),
            plane_3d: renderer_3d.create_mesh(
                gpu.device(),
                &MeshData::checkered_plane(12.0, 12.0, 12, 12),
                Some("RustForge Ground Plane"),
            ),
            cylinder_3d: renderer_3d.create_mesh(
                gpu.device(),
                &MeshData::cylinder(0.55, 1.5, 28),
                Some("RustForge Cylinder"),
            ),
            capsule_3d: renderer_3d.create_mesh(
                gpu.device(),
                &MeshData::capsule(0.45, 0.85, 24, 8),
                Some("RustForge Capsule"),
            ),
            glb_pyramid_3d,
            pbr_panel_tex_3d,
        };

        self.renderer_2d = Some(renderer_2d);
        self.renderer_3d = Some(renderer_3d);
        self.builtin_assets = Some(assets);

        self.hydrate_active_scene(gpu);
    }

    fn hydrate_active_scene(&mut self, gpu: &GpuContext<'static>) {
        if self.runtime.is_active() {
            self.hydrate_runtime_scene(gpu);
        } else {
            self.hydrate_editor_scene(gpu);
        }
    }

    fn hydrate_runtime_scene(&mut self, gpu: &GpuContext<'static>) {
        if let Some(mut rt_scene) = self.runtime.scene_mut().map(std::mem::take) {
            self.hydrate_scene_entities(&mut rt_scene, gpu);
            if let Some(slot) = self.runtime.scene_mut() {
                *slot = rt_scene;
            }
        }
    }

    fn hydrate_editor_scene(&mut self, gpu: &GpuContext<'static>) {
        let mut editor_scene = std::mem::take(&mut self.scene);
        self.hydrate_scene_entities(&mut editor_scene, gpu);
        self.scene = editor_scene;
    }

    fn hydrate_scene_entities(&mut self, scene: &mut Scene, gpu: &GpuContext<'static>) {
        let (Some(assets), Some(renderer_2d), Some(renderer_3d)) = (
            self.builtin_assets,
            self.renderer_2d.as_mut(),
            self.renderer_3d.as_mut(),
        ) else {
            return;
        };

        let sprite_descriptors: Vec<_> = scene
            .world
            .query::<SpriteComponent2D>()
            .into_iter()
            .map(|(e, s)| (e, s.clone()))
            .collect();

        for (entity, desc) in sprite_descriptors {
            if !desc.visible {
                continue;
            }
            let texture = match desc.texture_asset.as_deref() {
                Some(BACKDROP_TEXTURE_TOKEN) => assets.backdrop_2d,
                Some(DEFAULT_SPRITE_SHEET_PATH) => assets.sheet_2d,
                Some(custom_path) => {
                    let asset_id = AssetId::from_path(custom_path);
                    if let Some(&cached_tex) = self.gpu_textures_2d.get(&asset_id) {
                        cached_tex
                    } else if let Ok(img) = self.asset_manager.load_texture(custom_path) {
                        let handle = renderer_2d.create_texture(
                            gpu.device(),
                            gpu.queue(),
                            &img,
                            TextureFilter::Nearest,
                            Some(custom_path),
                        );
                        self.gpu_textures_2d.insert(asset_id, handle);
                        handle
                    } else {
                        assets.white_2d
                    }
                }
                None => assets.white_2d,
            };

            let sprite = Sprite::new(texture, desc.size)
                .with_color(desc.color)
                .with_uv_rect(desc.uv_rect)
                .with_layer_order(desc.sorting_layer, desc.z_order)
                .with_flip(desc.flip_x, desc.flip_y)
                .with_pivot(desc.pivot);
            scene.world.insert_component(entity, sprite);
        }

        let mesh_descriptors: Vec<_> = scene
            .world
            .query::<MeshComponent3D>()
            .into_iter()
            .map(|(e, m)| (e, m.clone()))
            .collect();

        for (entity, desc) in mesh_descriptors {
            let mesh = if let Some(primitive) = desc.primitive {
                match primitive {
                    Primitive3D::Cube => assets.cube_3d,
                    Primitive3D::Sphere => assets.sphere_3d,
                    Primitive3D::Plane => assets.plane_3d,
                    Primitive3D::Cylinder => assets.cylinder_3d,
                    Primitive3D::Capsule => assets.capsule_3d,
                }
            } else if desc.model_asset.as_deref() == Some(DEFAULT_GLB_MODEL_PATH) {
                let Some(glb_mesh) = assets.glb_pyramid_3d else {
                    continue;
                };
                glb_mesh
            } else {
                continue;
            };

            let is_light_marker = scene
                .world
                .get_component::<Tag>(entity)
                .is_some_and(|t| t.as_str() == "PointLightMarker");
            let is_hero_cube = scene
                .world
                .get_component::<Name>(entity)
                .is_some_and(|n| n.as_str() == "Forge Cube");

            let ambient_strength = if is_light_marker { 3.5 } else { 1.0 };
            let albedo_texture = is_hero_cube.then_some(assets.pbr_panel_tex_3d);
            let material = renderer_3d.create_material(Material3D {
                base_color: desc.base_color,
                roughness: desc.roughness,
                metallic: desc.metallic,
                ambient_strength,
                albedo_texture,
            });
            let mut renderer_comp = MeshRenderer3D::new(mesh, material);
            renderer_comp.visible = desc.visible;
            scene.world.insert_component(entity, renderer_comp);
        }

        scene.update_global_transforms();
    }

    fn save_scene_to_default_path(&mut self) {
        let rel = self.active_scene_rel.clone();
        match self.project.save_scene(&rel, &self.scene) {
            Ok(()) => {
                let _ = self.audio.play_file("assets/audio/chime.wav", 0.65, false);
                info!(
                    project = %self.project.manifest.name,
                    scene = %rel,
                    entities = self.scene.entity_count(),
                    "Saved active project scene (F5)"
                );
            }
            Err(err) => error!(
                scene = %rel,
                "Failed to save project scene: {err}"
            ),
        }
    }

    fn load_scene_from_default_path(&mut self) {
        let path = self.project.resolve_scene_path(&self.active_scene_rel);
        self.load_scene_from_path(&path);
    }

    fn load_scene_from_path(&mut self, path: &Path) {
        match Scene::load_from_file(path) {
            Ok(mut loaded) => {
                attach_preview_behaviors(&mut loaded);
                self.active_workspace = loaded.mode;
                self.scene = loaded;
                self.ui_state.selected_entity = self.scene.world.root_entities().first().copied();
                self.rebuild_2d_physics_world();
                self.rebuild_3d_physics_world();
                if let Some(gpu) = self.gpu.take() {
                    let mut gpu = gpu;
                    gpu.set_clear_color(clear_color_for_workspace(self.active_workspace));
                    self.hydrate_active_scene(&gpu);
                    self.gpu = Some(gpu);
                }
                self.update_window_title();
                info!(
                    path = %path.display(),
                    scene = %self.scene.name,
                    entities = self.scene.entity_count(),
                    workspace = %self.active_workspace,
                    "Loaded and hydrated scene from RON file"
                );
            }
            Err(err) => warn!(
                path = %path.display(),
                "Could not load scene (press F5 first to save): {err}"
            ),
        }
    }

    fn sync_entity_gpu(&mut self, entity: Entity) {
        let (Some(gpu), Some(assets), Some(renderer_2d), Some(renderer_3d)) = (
            self.gpu.as_ref(),
            self.builtin_assets,
            self.renderer_2d.as_mut(),
            self.renderer_3d.as_mut(),
        ) else {
            return;
        };

        if let Some(desc) = self
            .scene
            .world
            .get_component::<SpriteComponent2D>(entity)
            .cloned()
        {
            if desc.visible {
                let texture = match desc.texture_asset.as_deref() {
                    Some(BACKDROP_TEXTURE_TOKEN) => assets.backdrop_2d,
                    Some(DEFAULT_SPRITE_SHEET_PATH) => assets.sheet_2d,
                    Some(custom_path) => {
                        let asset_id = AssetId::from_path(custom_path);
                        if let Some(&cached_tex) = self.gpu_textures_2d.get(&asset_id) {
                            cached_tex
                        } else if let Ok(img) = self.asset_manager.load_texture(custom_path) {
                            let handle = renderer_2d.create_texture(
                                gpu.device(),
                                gpu.queue(),
                                &img,
                                TextureFilter::Nearest,
                                Some(custom_path),
                            );
                            self.gpu_textures_2d.insert(asset_id, handle);
                            handle
                        } else {
                            assets.white_2d
                        }
                    }
                    None => assets.white_2d,
                };
                let sprite = Sprite::new(texture, desc.size)
                    .with_color(desc.color)
                    .with_uv_rect(desc.uv_rect)
                    .with_layer_order(desc.sorting_layer, desc.z_order)
                    .with_flip(desc.flip_x, desc.flip_y)
                    .with_pivot(desc.pivot);
                self.scene.world.insert_component(entity, sprite);
            } else {
                self.scene.world.remove_component::<Sprite>(entity);
            }
        } else {
            self.scene.world.remove_component::<Sprite>(entity);
        }

        if let Some(desc) = self
            .scene
            .world
            .get_component::<MeshComponent3D>(entity)
            .cloned()
        {
            let existing_mesh = self
                .scene
                .world
                .get_component::<MeshRenderer3D>(entity)
                .map(|r| r.mesh);
            let mesh = if let Some(primitive) = desc.primitive {
                Some(match primitive {
                    Primitive3D::Cube => assets.cube_3d,
                    Primitive3D::Sphere => assets.sphere_3d,
                    Primitive3D::Plane => assets.plane_3d,
                    Primitive3D::Cylinder => assets.cylinder_3d,
                    Primitive3D::Capsule => assets.capsule_3d,
                })
            } else if desc.model_asset.as_deref() == Some(DEFAULT_GLB_MODEL_PATH) {
                assets.glb_pyramid_3d
            } else {
                existing_mesh
            };

            if let Some(mesh) = mesh {
                let is_light_marker = self
                    .scene
                    .world
                    .get_component::<Tag>(entity)
                    .is_some_and(|t| t.as_str() == "PointLightMarker");
                let is_hero_cube = self
                    .scene
                    .world
                    .get_component::<Name>(entity)
                    .is_some_and(|n| n.as_str() == "Forge Cube");
                let ambient_strength = if is_light_marker { 3.5 } else { 1.0 };
                let albedo_texture = is_hero_cube.then_some(assets.pbr_panel_tex_3d);
                let material_def = Material3D {
                    base_color: desc.base_color,
                    roughness: desc.roughness,
                    metallic: desc.metallic,
                    ambient_strength,
                    albedo_texture,
                };
                // Reuse existing GPU material slot in-place to avoid material leaks during Inspector drags
                let material = self
                    .scene
                    .world
                    .get_component::<MeshRenderer3D>(entity)
                    .map(|existing| existing.material)
                    .filter(|&handle| renderer_3d.update_material(handle, material_def))
                    .unwrap_or_else(|| renderer_3d.create_material(material_def));
                let mut renderer_comp = MeshRenderer3D::new(mesh, material);
                renderer_comp.visible = desc.visible;
                self.scene.world.insert_component(entity, renderer_comp);
            }
        } else {
            self.scene.world.remove_component::<MeshRenderer3D>(entity);
        }

        self.scene.update_global_transforms();
    }

    fn selected_entity_name(&self) -> Option<String> {
        self.ui_state.selected_entity.and_then(|e| {
            self.scene
                .world
                .get_component::<Name>(e)
                .map(|n| n.0.clone())
        })
    }

    fn record_undo(&mut self, label: impl Into<String>) {
        let sel_name = self.selected_entity_name();
        self.history
            .record_before_change(label, &self.scene, sel_name);
    }

    fn restore_scene_document(&mut self, doc: &SceneDocument, selected_name: Option<&str>) {
        match Scene::from_document(doc) {
            Ok(mut restored) => {
                attach_preview_behaviors(&mut restored);
                self.active_workspace = restored.mode;
                self.scene = restored;
                self.ui_state.selected_entity = selected_name.and_then(|name| {
                    self.scene
                        .world
                        .query::<Name>()
                        .into_iter()
                        .find(|(_, n)| n.as_str() == name)
                        .map(|(e, _)| e)
                });
                self.rebuild_2d_physics_world();
                self.rebuild_3d_physics_world();
                if let Some(gpu) = self.gpu.take() {
                    let mut gpu = gpu;
                    gpu.set_clear_color(clear_color_for_workspace(self.active_workspace));
                    self.hydrate_active_scene(&gpu);
                    self.gpu = Some(gpu);
                }
                self.update_window_title();
            }
            Err(err) => {
                error!("Failed to restore scene snapshot: {err}");
            }
        }
    }

    fn start_play_mode(&mut self) {
        if self.runtime.state() == RuntimeState::Paused {
            self.runtime.resume();
            self.audio.resume_all();
            self.ui_state.sim_state = SimulationState::Playing;
            return;
        }
        if self.runtime.state() == RuntimeState::Running {
            return;
        }
        self.saved_editor_camera_3d = Some(self.camera_3d);

        let sel_name = self.selected_entity_name();
        match self
            .runtime
            .play(&self.scene, sel_name.clone(), &self.tilemap_2d)
        {
            Ok(()) => {
                if let Some(rt_scene) = self.runtime.scene_mut() {
                    attach_preview_behaviors(rt_scene);
                }
                if let Some(gpu) = self.gpu.take() {
                    self.hydrate_runtime_scene(&gpu);
                    self.gpu = Some(gpu);
                }
                let _script_errs = self.runtime.load_project_scripts(&self.project.root_dir);
                self.sim_elapsed = 0.0;
                self.ui_state.sim_state = SimulationState::Playing;

                // Map selection by name into the isolated runtime scene
                if let (Some(name), Some(rt_scene)) = (sel_name.as_deref(), self.runtime.scene()) {
                    self.ui_state.selected_entity = rt_scene
                        .world
                        .query::<Name>()
                        .into_iter()
                        .find(|(_, n)| n.as_str() == name)
                        .map(|(e, _)| e);
                }

                // Trigger any AudioSourceComponent marked play_on_start
                let auto_clips: Vec<(String, f32, bool)> = self
                    .runtime
                    .scene()
                    .map(|s| {
                        s.world
                            .query::<AudioSourceComponent>()
                            .into_iter()
                            .filter(|(_, a)| a.play_on_start)
                            .map(|(_, a)| (a.clip_path.clone(), a.volume, a.looping))
                            .collect()
                    })
                    .unwrap_or_default();
                for (path, volume, looping) in auto_clips {
                    let _ = self.audio.play_file(&path, volume, looping);
                }
            }
            Err(err) => {
                error!("Failed to start Play Mode runtime: {err}");
            }
        }
    }

    fn pause_play_mode(&mut self) {
        if self.runtime.pause() {
            self.audio.pause_all();
            self.ui_state.sim_state = SimulationState::Paused;
        }
    }

    fn stop_play_mode(&mut self) {
        let restored = self.runtime.stop();
        self.audio.stop_all();
        self.ui_state.sim_state = SimulationState::Editing;
        self.sim_elapsed = 0.0;
        if let Some(prev_cam) = self.saved_editor_camera_3d.take() {
            self.camera_3d = prev_cam;
        }
        self.scene.update_global_transforms();

        if let Some((_, sel_name)) = restored {
            self.ui_state.selected_entity = sel_name.as_deref().and_then(|name| {
                self.scene
                    .world
                    .query::<Name>()
                    .into_iter()
                    .find(|(_, n)| n.as_str() == name)
                    .map(|(e, _)| e)
            });
        }
    }

    fn sync_physics_from_entity(&mut self, entity: Entity) {
        if self.runtime.is_active() {
            self.runtime.sync_physics_from_entity(entity);
            return;
        }
        let Some(transform) = self.scene.world.get_component::<Transform>(entity).copied() else {
            return;
        };
        if self.slime_entity == Some(entity) {
            self.physics_2d.set_position(
                entity,
                Vec2::new(transform.translation.x, transform.translation.y),
            );
        }
        if self.ball_3d_entity == Some(entity) {
            self.physics_3d.set_position(entity, transform.translation);
        }
    }

    fn spawn_glb_model(&mut self, path: &Path, position: Vec3) {
        self.record_undo("Spawn 3D Model");
        let (Some(gpu), Some(renderer_3d)) = (self.gpu.as_ref(), self.renderer_3d.as_mut()) else {
            return;
        };

        let asset_id = AssetId::from_path(path);
        let model_name = path
            .file_stem()
            .map_or_else(|| "Model3D".to_owned(), |s| s.to_string_lossy().into_owned());

        let cached_gpu = if let Some(&cached) = self.gpu_models_3d.get(&asset_id) {
            // Also register a cache hit in CPU AssetManager for telemetry consistency
            let _ = self.asset_manager.load_model(path);
            Some(cached)
        } else {
            match self.asset_manager.load_model(path) {
                Ok(model) => {
                    let Some(first_mesh) = model.meshes.first() else {
                        warn!(path = %path.display(), "GLB/glTF file contained no mesh primitives");
                        return;
                    };
                    let mesh_handle = renderer_3d.create_mesh(
                        gpu.device(),
                        &MeshData::from_imported_mesh(first_mesh),
                        Some(&model.name),
                    );
                    let imported_mat = first_mesh
                        .material_index
                        .and_then(|i| model.materials.get(i));
                    let albedo_texture = imported_mat
                        .and_then(|m| m.base_color_texture)
                        .and_then(|tex_idx| model.textures.get(tex_idx))
                        .map(|img| {
                            renderer_3d.create_texture(
                                gpu.device(),
                                gpu.queue(),
                                img,
                                Some("Imported glTF Albedo"),
                            )
                        });
                    let entry = CachedGpuModel3D {
                        mesh: mesh_handle,
                        albedo_texture,
                        base_color: imported_mat
                            .map_or(Color::rgb(0.92, 0.80, 0.42), |m| m.base_color),
                        roughness: imported_mat.map_or(0.35, |m| m.roughness),
                        metallic: imported_mat.map_or(0.2, |m| m.metallic),
                    };
                    self.gpu_models_3d.insert(asset_id, entry);
                    Some(entry)
                }
                Err(err) => {
                    error!(path = %path.display(), "Failed to import 3D model: {err}");
                    None
                }
            }
        };

        let Some(cached) = cached_gpu else {
            return;
        };

        let mat_handle = renderer_3d.create_material(Material3D {
            base_color: cached.base_color,
            roughness: cached.roughness,
            metallic: cached.metallic,
            ambient_strength: 1.0,
            albedo_texture: cached.albedo_texture,
        });

        let entity = self.scene.create_empty(model_name);
        self.scene
            .world
            .insert_component(entity, Transform::from_translation(position));
        self.scene.world.insert_component(
            entity,
            MeshComponent3D {
                primitive: None,
                model_asset: Some(path.to_string_lossy().into_owned()),
                base_color: cached.base_color,
                roughness: cached.roughness,
                metallic: cached.metallic,
                visible: true,
            },
        );
        self.scene
            .world
            .insert_component(entity, MeshRenderer3D::new(cached.mesh, mat_handle));
        self.scene.update_global_transforms();
        self.ui_state.selected_entity = Some(entity);
        self.set_workspace_mode(WorkspaceMode::Mode3D);
        info!(
            path = %path.display(),
            entity = entity.id(),
            pos = ?position,
            "Spawned cached 3D glTF/GLB model into scene"
        );
    }

    fn spawn_sprite_from_texture(&mut self, path: &Path, position: Vec2) {
        self.record_undo("Spawn 2D Sprite");
        let name = path
            .file_stem()
            .map_or_else(|| "Sprite".to_owned(), |s| s.to_string_lossy().into_owned());
        let entity = self.scene.create_empty(name);
        self.scene
            .world
            .insert_component(entity, Transform::from_xy(position.x, position.y));
        self.scene.world.insert_component(
            entity,
            SpriteComponent2D {
                texture_asset: Some(path.to_string_lossy().into_owned()),
                size: Vec2::splat(96.0),
                sorting_layer: 2,
                z_order: 4,
                ..SpriteComponent2D::default()
            },
        );
        self.sync_entity_gpu(entity);
        self.ui_state.selected_entity = Some(entity);
        self.set_workspace_mode(WorkspaceMode::Mode2D);
        info!(
            path = %path.display(),
            entity = entity.id(),
            pos = ?position,
            "Spawned textured 2D Sprite from Asset Browser"
        );
    }

    fn duplicate_entity(&mut self, source: Entity) {
        if !self.scene.world.is_alive(source) {
            return;
        }
        let name = self
            .scene
            .world
            .get_component::<Name>(source)
            .map_or_else(|| "Entity Copy".to_owned(), |n| format!("{} Copy", n.0));
        let new_entity = self.scene.create_empty(name);

        if let Some(mut t) = self.scene.world.get_component::<Transform>(source).copied() {
            t.translation += match self.active_workspace {
                WorkspaceMode::Mode2D => Vec3::new(32.0, 16.0, 0.0),
                WorkspaceMode::Mode3D => Vec3::new(0.8, 0.0, 0.8),
            };
            self.scene.world.insert_component(new_entity, t);
        }
        if let Some(a) = self.scene.world.get_component::<Active>(source).copied() {
            self.scene.world.insert_component(new_entity, a);
        }
        if let Some(s) = self
            .scene
            .world
            .get_component::<SpriteComponent2D>(source)
            .cloned()
        {
            self.scene.world.insert_component(new_entity, s);
        }
        if let Some(m) = self
            .scene
            .world
            .get_component::<MeshComponent3D>(source)
            .cloned()
        {
            self.scene.world.insert_component(new_entity, m);
        }
        if let Some(l) = self
            .scene
            .world
            .get_component::<LightComponent>(source)
            .copied()
        {
            self.scene.world.insert_component(new_entity, l);
        }
        if let Some(c) = self
            .scene
            .world
            .get_component::<CameraComponent>(source)
            .copied()
        {
            self.scene.world.insert_component(new_entity, c);
        }

        self.sync_entity_gpu(new_entity);
        self.ui_state.selected_entity = Some(new_entity);
        info!(source = source.id(), copy = new_entity.id(), "Duplicated entity");
    }

    fn trigger_physics_impulse(&mut self, horiz_hint: f32) {
        if !self.runtime.is_active() {
            self.start_play_mode();
        }
        match self.active_workspace {
            WorkspaceMode::Mode2D => {
                if let Some(pos) = self.runtime.trigger_2d_jump(horiz_hint) {
                    let _ = self.audio.play_file("assets/audio/jump.wav", 0.7, false);
                    let prev = self.particles_2d.position;
                    self.particles_2d.position = pos - Vec2::new(0.0, 20.0);
                    self.particles_2d.emit_burst(16);
                    self.particles_2d.position = prev;
                }
            }
            WorkspaceMode::Mode3D => {
                if self.runtime.trigger_3d_bounce() {
                    let _ = self.audio.play_file("assets/audio/bounce.wav", 0.7, false);
                }
            }
        }
    }

    fn build_viewport_stats(&self) -> ViewportStats {
        let (fps, frame_ms) = self.resources.get::<Time>().map_or((0.0, 0.0), |t| {
            (t.fps(), t.delta_seconds() * 1000.0)
        });
        let stats_2d = self.renderer_2d.as_ref().map(Renderer2D::last_stats);
        let stats_3d = self.renderer_3d.as_ref().map(Renderer3D::last_stats);
        let adapter_name = self
            .gpu
            .as_ref()
            .map_or_else(|| "No GPU".to_owned(), |g| g.adapter_info().name.clone());
        let entity_count = self
            .runtime
            .scene()
            .map_or_else(|| self.scene.entity_count(), Scene::entity_count);
        let (physics_2d_bodies, physics_3d_bodies) = if self.runtime.is_active() {
            (
                self.runtime.physics_2d().body_count(),
                self.runtime.physics_3d().body_count(),
            )
        } else {
            (self.physics_2d.body_count(), self.physics_3d.body_count())
        };

        ViewportStats {
            fps,
            frame_ms,
            workspace: self.active_workspace,
            adapter_name,
            entity_count,
            sprites_2d: stats_2d.map_or(0, |s| s.sprite_count),
            draw_calls_2d: stats_2d.map_or(0, |s| s.draw_calls),
            tilemap_tiles: self.tilemap_2d.total_tile_count(),
            physics_2d_bodies,
            meshes_3d: stats_3d.map_or(0, |s| s.mesh_count),
            triangles_3d: stats_3d.map_or(0, |s| s.triangle_count),
            physics_3d_bodies,
            lighting_2d_enabled: self.lighting_2d_enabled,
            pixel_perfect_2d: self.camera_2d.pixel_perfect,
            ortho_3d: self.camera_3d.is_orthographic(),
            skybox_3d_enabled: self
                .renderer_3d
                .as_ref()
                .is_none_or(Renderer3D::skybox_enabled),
            shadows_3d_enabled: self
                .renderer_3d
                .as_ref()
                .is_none_or(Renderer3D::shadows_enabled),
            audio_available: self.audio.is_available(),
            audio_muted: self.audio.is_muted(),
            audio_volume: self.audio.master_volume(),
            project_name: self.project.manifest.name.clone(),
            active_scene_rel: self.active_scene_rel.clone(),
            gpu_3d_meshes: self.renderer_3d.as_ref().map_or(0, Renderer3D::mesh_count),
            gpu_3d_materials: self.renderer_3d.as_ref().map_or(0, Renderer3D::material_count),
            gpu_3d_textures: self.renderer_3d.as_ref().map_or(0, Renderer3D::texture_count),
            gpu_2d_textures_cached: self.gpu_textures_2d.len(),
            audio_clips_cached: self.audio.loaded_clip_count(),
        }
    }

    fn import_asset_from_path(&mut self, source_path: &Path) {
        match self.asset_manager.import_file(source_path, Path::new("assets")) {
            Ok(asset_ref) => {
                let msg = format!("Imported {} -> {}", asset_ref.kind.label(), asset_ref.path);
                info!(path = %asset_ref.path, id = %asset_ref.id, "Imported asset into project");
                self.ui_state.import_status = Some((true, msg));
                self.ui_state.selected_asset = Some(PathBuf::from(&asset_ref.path));
                self.ui_state.set_asset_dir(
                    Path::new("assets").join(asset_ref.kind.default_subdir()),
                );
            }
            Err(err) => {
                let msg = format!("Import failed: {err}");
                error!("{msg}");
                self.ui_state.import_status = Some((false, msg));
            }
        }
    }

    fn execute_editor_actions(&mut self, event_loop: &ActiveEventLoop) {
        let actions = self.ui_state.drain_actions();
        for action in actions {
            match action {
                EditorAction::SetWorkspace(mode) => self.set_workspace_mode(mode),
                EditorAction::NewDefaultScene => {
                    self.record_undo("New Default Scene");
                    let mut scene = create_default_editor_scene(self.active_workspace);
                    attach_preview_behaviors(&mut scene);
                    self.scene = scene;
                    self.sim_elapsed = 0.0;
                    self.rebuild_2d_physics_world();
                    self.rebuild_3d_physics_world();
                    if let Some(gpu) = self.gpu.take() {
                        self.hydrate_active_scene(&gpu);
                        self.gpu = Some(gpu);
                    }
                    self.ui_state.selected_entity = self.scene.world.root_entities().first().copied();
                    info!("Reset to default 2D/3D sandbox scene");
                }
                EditorAction::SaveScene => {
                    self.save_scene_to_default_path();
                    self.ui_state.refresh_asset_entries();
                }
                EditorAction::LoadScenePath(path) => {
                    self.record_undo("Load Scene");
                    self.load_scene_from_path(&path);
                }
                EditorAction::ExitApp => {
                    info!("Exit requested from editor menu");
                    event_loop.exit();
                }
                EditorAction::Undo => {
                    let sel = self.selected_entity_name();
                    if let Some(snap) = self.history.undo(&self.scene, sel) {
                        info!(action = %snap.label, "Undo applied");
                        self.restore_scene_document(&snap.document, snap.selected_name.as_deref());
                    }
                }
                EditorAction::Redo => {
                    let sel = self.selected_entity_name();
                    if let Some(snap) = self.history.redo(&self.scene, sel) {
                        info!(action = %snap.label, "Redo applied");
                        self.restore_scene_document(&snap.document, snap.selected_name.as_deref());
                    }
                }
                EditorAction::PushUndoSnapshot(label) => {
                    self.record_undo(label);
                }
                EditorAction::CreateGameObject { kind, parent } => {
                    self.record_undo(format!("Create {kind:?}"));
                    let name = format!("{kind:?}");
                    let entity = self.scene.create_object(name, kind);
                    if let Some(parent_entity) = parent {
                        let _ = self.scene.set_parent(entity, parent_entity);
                    } else if matches!(
                        kind,
                        GameObjectKind::Cube3D
                            | GameObjectKind::Sphere3D
                            | GameObjectKind::Cylinder3D
                            | GameObjectKind::Capsule3D
                    ) {
                        self.scene
                            .world
                            .insert_component(entity, Transform::from_xyz(0.0, 1.0, 0.0));
                    }
                    self.sync_entity_gpu(entity);
                    self.ui_state.selected_entity = Some(entity);
                    info!(kind = ?kind, entity = entity.id(), "Created GameObject");
                }
                EditorAction::SpawnGlbModelAt { path, position } => {
                    self.spawn_glb_model(&path, position);
                }
                EditorAction::SpawnSpriteFromTexture { path, position } => {
                    self.spawn_sprite_from_texture(&path, position);
                }
                EditorAction::ImportAssetFile(source_path) => {
                    self.import_asset_from_path(&source_path);
                }
                EditorAction::OpenNativeFilePicker => {
                    if self.file_picker_rx.is_none() {
                        self.file_picker_rx = Some(spawn_asset_file_picker());
                        self.ui_state.file_picker_active = true;
                        info!("Opened native Windows File Explorer asset picker");
                    }
                }
                EditorAction::GenerateSampleTexture(file_name) => {
                    let out_path = Path::new("assets").join("textures").join(&file_name);
                    let img = ImageData::checkerboard(
                        128,
                        128,
                        16,
                        [245, 166, 35, 255],
                        [44, 52, 74, 255],
                    );
                    match img.save_png(&out_path) {
                        Ok(()) => {
                            let _ = self.asset_manager.invalidate(&out_path);
                            let asset_ref = self.asset_manager.register_path(&out_path);
                            let _ = self.asset_manager.load_texture(&out_path);
                            self.ui_state.thumbnails.remove(&asset_ref.id);
                            self.ui_state.selected_asset = Some(out_path.clone());
                            self.ui_state.set_asset_dir(Path::new("assets").join("textures"));
                            let msg = format!("Generated texture: {}", asset_ref.path);
                            info!(path = %asset_ref.path, "Generated procedural texture asset");
                            self.ui_state.import_status = Some((true, msg));
                        }
                        Err(err) => {
                            let msg = format!("Failed to generate texture: {err}");
                            error!("{msg}");
                            self.ui_state.import_status = Some((false, msg));
                        }
                    }
                }
                EditorAction::ClearAssetCache => {
                    self.asset_manager.clear_cache();
                    self.ui_state.thumbnails.clear();
                    self.gpu_textures_2d.clear();
                    self.gpu_models_3d.clear();
                    info!("Cleared CPU, UI thumbnail, and GPU asset caches");
                }
                EditorAction::DuplicateEntity(entity) => {
                    self.record_undo("Duplicate Entity");
                    self.duplicate_entity(entity);
                }
                EditorAction::DeleteEntity(entity) => {
                    self.record_undo("Delete Entity");
                    let removed = self.scene.delete_entity(entity);
                    if self.ui_state.selected_entity == Some(entity) {
                        self.ui_state.selected_entity = None;
                    }
                    if self.ui_state.renaming_entity == Some(entity) {
                        self.ui_state.renaming_entity = None;
                    }
                    self.scene.update_global_transforms();
                    info!(entity = entity.id(), removed, "Deleted entity from scene");
                }
                EditorAction::ReparentEntity { child, new_parent } => {
                    self.record_undo("Reparent Entity");
                    match self.scene.set_parent(child, new_parent) {
                        Ok(()) => {
                            self.scene.update_global_transforms();
                            info!(
                                child = child.id(),
                                parent = new_parent.id(),
                                "Reparented entity via Hierarchy drag-and-drop"
                            );
                        }
                        Err(err) => {
                            warn!("Could not reparent entity: {err}");
                        }
                    }
                }
                EditorAction::UnparentEntity(entity) => {
                    self.record_undo("Unparent Entity");
                    if self.scene.remove_parent(entity) {
                        self.scene.update_global_transforms();
                        info!(entity = entity.id(), "Detached entity from parent");
                    }
                }
                EditorAction::AddComponent { entity, kind } => {
                    self.record_undo(format!("Add {kind}"));
                    match kind {
                        "sprite2d" => {
                            self.scene
                                .world
                                .insert_component(entity, SpriteComponent2D::default());
                        }
                        "mesh3d" => {
                            self.scene.world.insert_component(
                                entity,
                                MeshComponent3D::primitive(
                                    Primitive3D::Cube,
                                    Color::rgb(0.85, 0.45, 0.22),
                                ),
                            );
                        }
                        "light" => {
                            self.scene
                                .world
                                .insert_component(entity, LightComponent::point(Color::WHITE, 2.0, 12.0));
                        }
                        "camera" => {
                            let cam = match self.active_workspace {
                                WorkspaceMode::Mode2D => CameraComponent::default_2d(),
                                WorkspaceMode::Mode3D => CameraComponent::default_3d(),
                            };
                            self.scene.world.insert_component(entity, cam);
                        }
                        "audio" => {
                            self.scene
                                .world
                                .insert_component(entity, AudioSourceComponent::default());
                        }
                        "script" => {
                            let default_script = self
                                .project
                                .list_script_files()
                                .into_iter()
                                .next()
                                .unwrap_or_else(|| {
                                    let rel = "scripts/behavior.rf".to_owned();
                                    let _ = self.project.save_script(
                                        &rel,
                                        script_preset_source(ScriptPreset::Empty),
                                    );
                                    rel
                                });
                            self.scene
                                .world
                                .insert_component(entity, ScriptComponent::new(default_script));
                        }
                        _ => {}
                    }
                    self.sync_entity_gpu(entity);
                    info!(entity = entity.id(), component = kind, "Added component");
                }
                EditorAction::RemoveComponent { entity, kind } => {
                    self.record_undo(format!("Remove {kind}"));
                    match kind {
                        "sprite2d" => {
                            self.scene.world.remove_component::<SpriteComponent2D>(entity);
                        }
                        "mesh3d" => {
                            self.scene.world.remove_component::<MeshComponent3D>(entity);
                        }
                        "light" => {
                            self.scene.world.remove_component::<LightComponent>(entity);
                        }
                        "camera" => {
                            self.scene.world.remove_component::<CameraComponent>(entity);
                        }
                        "audio" => {
                            self.scene
                                .world
                                .remove_component::<AudioSourceComponent>(entity);
                        }
                        "script" => {
                            self.scene
                                .world
                                .remove_component::<ScriptComponent>(entity);
                        }
                        _ => {}
                    }
                    self.sync_entity_gpu(entity);
                    info!(entity = entity.id(), component = kind, "Removed component");
                }
                EditorAction::SyncEntityGpu(entity) => self.sync_entity_gpu(entity),
                EditorAction::SyncPhysicsFromEntity(entity) => self.sync_physics_from_entity(entity),
                EditorAction::PlaySimulation => self.start_play_mode(),
                EditorAction::PauseSimulation => self.pause_play_mode(),
                EditorAction::StopSimulation => self.stop_play_mode(),
                EditorAction::ResetCamera => match self.active_workspace {
                    WorkspaceMode::Mode2D => {
                        self.camera_2d.position = Vec2::ZERO;
                        self.camera_2d.set_zoom(1.0);
                        if let Some(slime) = self.slime_entity {
                            self.physics_2d.set_position(slime, SLIME_SPAWN_POS);
                        }
                        info!("Reset 2D camera and respawned Physics Slime");
                    }
                    WorkspaceMode::Mode3D => {
                        let aspect = self.camera_3d.aspect_ratio;
                        self.camera_3d = Camera3D::default();
                        self.camera_3d.aspect_ratio = aspect;
                        if let Some(ball) = self.ball_3d_entity {
                            self.physics_3d.set_position(ball, PHYSICS_BALL_3D_SPAWN);
                        }
                        info!("Reset 3D camera and respawned 3D Physics Sphere");
                    }
                },
                EditorAction::ToggleLighting2D => {
                    self.lighting_2d_enabled = !self.lighting_2d_enabled;
                    self.update_window_title();
                }
                EditorAction::TogglePixelPerfect2D => {
                    self.camera_2d.pixel_perfect = !self.camera_2d.pixel_perfect;
                    self.update_window_title();
                }
                EditorAction::ToggleProjection3D => {
                    self.camera_3d.toggle_projection();
                    self.update_window_title();
                }
                EditorAction::ToggleSkybox3D => {
                    if let Some(r3d) = self.renderer_3d.as_mut() {
                        let next = !r3d.skybox_enabled();
                        r3d.set_skybox_enabled(next);
                    }
                    self.update_window_title();
                }
                EditorAction::ToggleShadows3D => {
                    if let Some(r3d) = self.renderer_3d.as_mut() {
                        let next = !r3d.shadows_enabled();
                        r3d.set_shadows_enabled(next);
                        info!(shadows_3d = next, "Toggled 3D directional PCF shadows");
                    }
                }
                EditorAction::TriggerPhysicsImpulse => {
                    self.ui_state.sim_state = SimulationState::Playing;
                    self.trigger_physics_impulse(0.0);
                }
                EditorAction::PlayAudioFile {
                    path,
                    volume,
                    looping,
                } => match self.audio.play_file(&path, volume, looping) {
                    Ok(()) => info!(
                        path = %path.display(),
                        volume,
                        looping,
                        "Playing audio clip via Kira"
                    ),
                    Err(err) => error!(path = %path.display(), "Audio playback failed: {err}"),
                },
                EditorAction::StopAllAudio => {
                    self.audio.stop_all();
                    info!("Stopped all playing audio voices");
                }
                EditorAction::SetMasterVolume(vol) => {
                    self.audio.set_master_volume(vol);
                }
                EditorAction::SetAudioMuted(muted) => {
                    self.audio.set_muted(muted);
                    info!(muted, "Toggled master audio mute");
                }
                EditorAction::CreateProject {
                    name,
                    author,
                    default_workspace,
                    use_starter_scene,
                } => {
                    if self.runtime.is_active() {
                        self.stop_play_mode();
                    }
                    let starter = use_starter_scene
                        .then(|| create_default_editor_scene(default_workspace));
                    match ProjectManager::create_project(
                        "projects",
                        &name,
                        &author,
                        default_workspace,
                        starter.as_ref(),
                    ) {
                        Ok(new_proj) => {
                            let startup = new_proj.manifest.settings.startup_scene.clone();
                            let startup_path = new_proj.resolve_scene_path(&startup);
                            self.project = new_proj;
                            self.active_scene_rel = startup;
                            self.history.clear();
                            self.load_scene_from_path(&startup_path);
                            self.set_workspace_mode(default_workspace);
                            self.asset_manager.scan_directory(&self.project.root_dir);
                            self.ui_state.mark_project_opened(&self.project.root_dir);
                            self.ui_state.show_new_project_modal = false;
                            self.ui_state.project_status = Some((
                                true,
                                format!("Created and opened project '{}'", self.project.manifest.name),
                            ));
                            let _ = self.audio.play_file("assets/audio/chime.wav", 0.65, false);
                        }
                        Err(err) => {
                            let msg = format!("Could not create project: {err}");
                            error!("{msg}");
                            self.ui_state.project_status = Some((false, msg));
                        }
                    }
                }
                EditorAction::OpenProjectDir(dir) => {
                    if self.runtime.is_active() {
                        self.stop_play_mode();
                    }
                    match ProjectManager::open_project(&dir) {
                        Ok(opened) => {
                            let startup = opened.manifest.settings.startup_scene.clone();
                            let startup_path = opened.resolve_scene_path(&startup);
                            let pref_ws = opened.manifest.settings.default_workspace;
                            let first_script = opened.list_script_files().into_iter().next();
                            let first_src = first_script
                                .as_deref()
                                .and_then(|rel| opened.load_script(rel).ok());
                            self.project = opened;
                            self.active_scene_rel = startup;
                            self.history.clear();
                            self.load_scene_from_path(&startup_path);
                            self.set_workspace_mode(pref_ws);
                            self.asset_manager.scan_directory(&self.project.root_dir);
                            self.ui_state.mark_project_opened(&self.project.root_dir);
                            self.ui_state.show_open_project_modal = false;
                            self.ui_state.show_project_hub = false;
                            self.ui_state.script_editor_active = false;
                            self.ui_state.script_workspace.clear_tabs();
                            if let (Some(rel), Some(src)) = (&first_script, &first_src) {
                                self.ui_state
                                    .script_workspace
                                    .open_or_focus_tab(rel, src.clone());
                            }
                            self.ui_state.active_script_path = first_script;
                            self.ui_state.script_editor_buffer = first_src.unwrap_or_default();
                            self.ui_state.script_editor_dirty = false;
                            self.ui_state.project_status = Some((
                                true,
                                format!("Opened project '{}'", self.project.manifest.name),
                            ));
                        }
                        Err(err) => {
                            let msg = format!("Failed to open project: {err}");
                            error!("{msg}");
                            self.ui_state.project_status = Some((false, msg));
                        }
                    }
                }
                EditorAction::DeleteProjectDir(dir) => {
                    let deleting_active = dir.to_string_lossy().replace('\\', "/")
                        == self.project.root_dir.to_string_lossy().replace('\\', "/");
                    if deleting_active && self.runtime.is_active() {
                        self.stop_play_mode();
                    }
                    match ProjectManager::delete_project(&dir) {
                        Ok(()) => {
                            self.ui_state.remove_recent_project(&dir);
                            if deleting_active {
                                // Switch cleanly to another existing project or recreate default_project
                                if let Some(first) = self.ui_state.discovered_projects.first() {
                                    let fallback_dir = first.root_dir.clone();
                                    if let Ok(opened) = ProjectManager::open_project(&fallback_dir) {
                                        let startup =
                                            opened.manifest.settings.startup_scene.clone();
                                        let startup_path = opened.resolve_scene_path(&startup);
                                        self.project = opened;
                                        self.active_scene_rel = startup;
                                        self.load_scene_from_path(&startup_path);
                                    }
                                } else {
                                    let starter =
                                        create_default_editor_scene(self.active_workspace);
                                    if let Ok(def_proj) = ProjectManager::ensure_default_project(
                                        "projects",
                                        self.active_workspace,
                                        &starter,
                                    ) {
                                        self.project = def_proj;
                                        self.active_scene_rel = self
                                            .project
                                            .manifest
                                            .settings
                                            .startup_scene
                                            .clone();
                                        self.ui_state.refresh_discovered_projects();
                                    }
                                }
                            }
                            let msg = format!("Deleted project '{}'", dir.display());
                            info!("{msg}");
                            self.ui_state.project_status = Some((true, msg));
                        }
                        Err(err) => {
                            let msg = format!("Failed to delete project: {err}");
                            error!("{msg}");
                            self.ui_state.project_status = Some((false, msg));
                        }
                    }
                }
                EditorAction::OpenFolderInExplorer(dir) => {
                    open_directory_in_file_manager(&dir);
                }
                EditorAction::SaveProject => {
                    let scene_res = self
                        .project
                        .save_scene(&self.active_scene_rel, &self.scene);
                    let manifest_res = self.project.save();
                    match (scene_res, manifest_res) {
                        (Ok(()), Ok(())) => {
                            let _ = self.audio.play_file("assets/audio/chime.wav", 0.65, false);
                            let msg = format!(
                                "Saved project '{}' and {}",
                                self.project.manifest.name, self.active_scene_rel
                            );
                            info!("{msg}");
                            self.ui_state.project_status = Some((true, msg));
                            self.ui_state.refresh_discovered_projects();
                        }
                        (Err(e), _) | (_, Err(e)) => {
                            let msg = format!("Failed to save project: {e}");
                            error!("{msg}");
                            self.ui_state.project_status = Some((false, msg));
                        }
                    }
                }
                EditorAction::CreateProjectScene { name, mode } => {
                    if self.runtime.is_active() {
                        self.stop_play_mode();
                    }
                    match self.project.create_scene(&name, mode, None) {
                        Ok(rel_path) => {
                            let full_path = self.project.resolve_scene_path(&rel_path);
                            self.active_scene_rel = rel_path.clone();
                            self.history.clear();
                            self.load_scene_from_path(&full_path);
                            self.set_workspace_mode(mode);
                            self.ui_state.project_status = Some((
                                true,
                                format!("Created and opened scene '{rel_path}'"),
                            ));
                        }
                        Err(err) => {
                            let msg = format!("Failed to create scene: {err}");
                            error!("{msg}");
                            self.ui_state.project_status = Some((false, msg));
                        }
                    }
                }
                EditorAction::OpenProjectScene(rel_path) => {
                    if self.runtime.is_active() {
                        self.stop_play_mode();
                    }
                    let full_path = self.project.resolve_scene_path(&rel_path);
                    self.active_scene_rel = rel_path.clone();
                    self.history.clear();
                    self.load_scene_from_path(&full_path);
                    self.ui_state.project_status =
                        Some((true, format!("Opened scene '{rel_path}'")));
                }
                EditorAction::ExportProjectBuild => {
                    // Save latest scene & manifest before exporting so the bundle is up to date
                    let _ = self.project.save_scene(&self.active_scene_rel, &self.scene);
                    let _ = self.project.save();
                    let report = ExportPipeline::export_project(
                        &self.project,
                        &ExportOptions::default(),
                    );
                    if report.success {
                        let _ = self.audio.play_file("assets/audio/chime.wav", 0.7, false);
                    }
                    self.ui_state.last_export_report = Some(report);
                }
                EditorAction::CreateProjectFromTemplate {
                    name,
                    author,
                    template,
                } => {
                    if self.runtime.is_active() {
                        self.stop_play_mode();
                    }
                    match ProjectManager::create_project_from_template(
                        "projects",
                        &name,
                        &author,
                        template,
                    ) {
                        Ok(new_proj) => {
                            let startup = new_proj.manifest.settings.startup_scene.clone();
                            let startup_path = new_proj.resolve_scene_path(&startup);
                            let pref_ws = new_proj.manifest.settings.default_workspace;
                            let first_script = new_proj.list_script_files().into_iter().next();
                            let first_src = first_script
                                .as_deref()
                                .and_then(|rel| new_proj.load_script(rel).ok());

                            self.project = new_proj;
                            self.active_scene_rel = startup;
                            self.history.clear();
                            self.load_scene_from_path(&startup_path);
                            self.set_workspace_mode(pref_ws);
                            self.asset_manager.scan_directory(&self.project.root_dir);
                            self.ui_state.mark_project_opened(&self.project.root_dir);
                            self.ui_state.show_project_hub = false;
                            self.ui_state.show_new_project_modal = false;
                            self.ui_state.script_editor_active = false;
                            self.ui_state.script_workspace.clear_tabs();
                            if let (Some(rel), Some(src)) = (&first_script, &first_src) {
                                self.ui_state
                                    .script_workspace
                                    .open_or_focus_tab(rel, src.clone());
                            }
                            self.ui_state.active_script_path = first_script;
                            self.ui_state.script_editor_buffer = first_src.unwrap_or_default();
                            self.ui_state.script_editor_dirty = false;
                            self.ui_state.new_project_name.clear();
                            self.ui_state.project_status = Some((
                                true,
                                format!(
                                    "Created '{}' from {} template",
                                    self.project.manifest.name,
                                    template.title()
                                ),
                            ));
                            let _ = self.audio.play_file("assets/audio/chime.wav", 0.65, false);
                        }
                        Err(err) => {
                            let msg = format!("Could not create template project: {err}");
                            error!("{msg}");
                            self.ui_state.project_status = Some((false, msg));
                        }
                    }
                }
                EditorAction::OpenScriptInEditor(rel_path) => {
                    let full = self.project.root_dir.join(&rel_path);
                    let load_res = self
                        .project
                        .load_script(&rel_path)
                        .or_else(|_| std::fs::read_to_string(&full).map_err(|e| rustforge_project::ProjectError::Io { path: full, source: e }));
                    match load_res {
                        Ok(src) => {
                            if let Some(target_line) = self.ui_state.script_jump_to_line.take() {
                                self.ui_state.script_workspace.open_at_line(
                                    &rel_path,
                                    src.clone(),
                                    target_line,
                                    1,
                                );
                            } else {
                                self.ui_state
                                    .script_workspace
                                    .open_or_focus_tab(&rel_path, src.clone());
                            }
                            self.ui_state.active_script_path = Some(rel_path.clone());
                            self.ui_state.script_editor_buffer = src;
                            self.ui_state.script_editor_dirty = false;
                            self.ui_state.script_editor_active = true;
                            info!(script = %rel_path, "Opened script in built-in Code Editor");
                        }
                        Err(err) => {
                            warn!(script = %rel_path, "Could not open script: {err}");
                        }
                    }
                }
                EditorAction::SaveScriptFile { rel_path, source } => {
                    let save_res = if rel_path.starts_with("scripts/") {
                        self.project
                            .save_script(&rel_path, &source)
                            .map_err(|e| e.to_string())
                    } else {
                        let full = self.project.root_dir.join(&rel_path);
                        std::fs::write(&full, &source).map_err(|e| e.to_string())
                    };
                    match save_res {
                        Ok(()) => {
                            self.ui_state.script_editor_dirty = false;
                            self.ui_state.script_workspace.mark_saved(&rel_path);
                            let _ = self.audio.play_file("assets/audio/chime.wav", 0.5, false);
                            info!(script = %rel_path, "Saved file from Code Editor");
                        }
                        Err(err) => {
                            error!(script = %rel_path, "Failed to save file: {err}");
                            self.ui_state
                                .script_workspace
                                .push_output(format!("[Error] Save failed ({rel_path}): {err}"));
                        }
                    }
                }
                EditorAction::CreateScriptFile {
                    name,
                    preset,
                    attach_to,
                } => {
                    let slug = sanitize_slug(name.trim_end_matches(".rf"));
                    if !slug.is_empty() {
                        let rel_path = format!("scripts/{slug}.rf");
                        let source = script_preset_source(preset).to_owned();
                        match self.project.save_script(&rel_path, &source) {
                            Ok(()) => {
                                if let Some(entity) = attach_to {
                                    if self.scene.world.is_alive(entity) {
                                        self.record_undo("Attach New Script");
                                        self.scene.world.insert_component(
                                            entity,
                                            ScriptComponent::new(&rel_path),
                                        );
                                    }
                                }
                                self.ui_state
                                    .script_workspace
                                    .open_or_focus_tab(&rel_path, source.clone());
                                self.ui_state.script_workspace.invalidate_file_cache();
                                self.ui_state.script_workspace.push_output(format!(
                                    "[Created] {rel_path} ({})",
                                    preset.label()
                                ));
                                self.ui_state.active_script_path = Some(rel_path.clone());
                                self.ui_state.script_editor_buffer = source;
                                self.ui_state.script_editor_dirty = false;
                                self.ui_state.new_script_name.clear();
                                self.ui_state.script_editor_active = true;
                                info!(script = %rel_path, preset = preset.label(), "Created ForgeScript file");
                            }
                            Err(err) => {
                                error!(script = %rel_path, "Failed to create script: {err}");
                            }
                        }
                    }
                }
                EditorAction::FocusSelectedEntity => {
                    if let Some(sel) = self.ui_state.selected_entity {
                        let active_scene = self.runtime.scene().unwrap_or(&self.scene);
                        if let Some(global) = active_scene.world.world_transform_of(sel) {
                            match self.active_workspace {
                                WorkspaceMode::Mode2D => {
                                    self.camera_2d.position =
                                        Vec2::new(global.translation.x, global.translation.y);
                                    info!(entity = sel.id(), "Focused 2D camera on selected entity (F)");
                                }
                                WorkspaceMode::Mode3D => {
                                    self.camera_3d.target = global.translation;
                                    let scale = global
                                        .scale
                                        .x
                                        .abs()
                                        .max(global.scale.y.abs())
                                        .max(global.scale.z.abs())
                                        .max(0.5);
                                    self.camera_3d.distance = (scale * 4.5).clamp(2.5, 18.0);
                                    info!(entity = sel.id(), "Focused 3D camera on selected entity (F)");
                                }
                            }
                        }
                    }
                }
                EditorAction::ResetLayout => {
                    self.ui_state.dock_state = default_unity_dock_state();
                    self.ui_state.layout_dirty = false;
                    let _ = save_dock_layout(&self.ui_state.dock_state, DEFAULT_LAYOUT_PATH);
                    info!("Reset editor dock layout to Unity default");
                }
                EditorAction::DownloadStarterPacks => {
                    if self.pack_download_rx.is_none() {
                        self.ui_state.pack_download.in_progress = true;
                        self.ui_state.pack_download.completed_files = 0;
                        self.ui_state.pack_download.total_files = total_starter_file_count();
                        self.ui_state.pack_download.bytes_downloaded = 0;
                        self.ui_state.pack_download.current_file = "Connecting to GitHub...".to_owned();
                        self.ui_state.pack_download.last_error = None;
                        self.ui_state.pack_download.last_success = None;
                        self.pack_download_rx = Some(spawn_starter_packs_download(
                            PathBuf::from("."),
                            OFFICIAL_ASSETS_BASE_URL.to_owned(),
                        ));
                        info!("Started online Starter Assets download from GitHub");
                    }
                }
                EditorAction::ResetStarterPacks => {
                    if let Err(err) = reset_starter_packs_manifest(Path::new(".")) {
                        error!("{err}");
                        self.ui_state.pack_download.last_error = Some(err);
                    } else {
                        self.ui_state.starter_packs = StarterPacksStatus::scan(Path::new("."));
                        self.ui_state.pack_download.last_success = None;
                        self.ui_state.pack_download.last_error = None;
                        info!("Reset local Starter Assets manifest status");
                    }
                }
                EditorAction::ResetProfiler => {
                    self.profiler.clear();
                    info!("Cleared Performance Profiler sample history");
                }
            }
        }
    }

    fn process_frame_core(&mut self, event_loop: &ActiveEventLoop) -> bool {
        // Poll non-blocking native OS File Explorer picker if open
        if let Some(rx) = self.file_picker_rx.as_ref() {
            match rx.try_recv() {
                Ok(Some(chosen_path)) => {
                    self.file_picker_rx = None;
                    self.ui_state.file_picker_active = false;
                    self.ui_state.import_source_path = chosen_path.to_string_lossy().into_owned();
                    self.import_asset_from_path(&chosen_path);
                }
                Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.file_picker_rx = None;
                    self.ui_state.file_picker_active = false;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }

        // Poll non-blocking online Starter Assets downloader events
        if let Some(rx) = self.pack_download_rx.as_ref() {
            let mut finished = false;
            loop {
                match rx.try_recv() {
                    Ok(DownloadEvent::DownloadingFile {
                        completed_files,
                        total_files,
                        rel_path,
                    }) => {
                        self.ui_state.pack_download.completed_files = completed_files;
                        self.ui_state.pack_download.total_files = total_files;
                        self.ui_state.pack_download.current_file = rel_path;
                    }
                    Ok(DownloadEvent::FileCompleted {
                        completed_files,
                        total_files,
                        rel_path,
                        bytes,
                    }) => {
                        self.ui_state.pack_download.completed_files = completed_files;
                        self.ui_state.pack_download.total_files = total_files;
                        self.ui_state.pack_download.current_file = rel_path;
                        self.ui_state.pack_download.bytes_downloaded += bytes;
                    }
                    Ok(DownloadEvent::FinishedOk {
                        total_files,
                        total_bytes,
                    }) => {
                        self.ui_state.pack_download.in_progress = false;
                        self.ui_state.pack_download.completed_files = total_files;
                        self.ui_state.pack_download.total_files = total_files;
                        self.ui_state.pack_download.bytes_downloaded = total_bytes;
                        self.ui_state.pack_download.last_error = None;
                        self.ui_state.pack_download.last_success = Some(format!(
                            "Starter Assets terpasang ({total_files} file, {:.1} KB) dari GitHub.",
                            total_bytes as f64 / 1024.0
                        ));
                        self.ui_state.starter_packs = StarterPacksStatus::scan(Path::new("."));
                        self.asset_manager.scan_directory("assets");
                        self.ui_state.refresh_asset_entries();
                        finished = true;
                        break;
                    }
                    Ok(DownloadEvent::Failed { error }) => {
                        self.ui_state.pack_download.in_progress = false;
                        self.ui_state.pack_download.last_error = Some(error);
                        self.ui_state.starter_packs = StarterPacksStatus::scan(Path::new("."));
                        finished = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.ui_state.pack_download.in_progress = false;
                        finished = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }
            }
            if finished {
                self.pack_download_rx = None;
            }
        }

        let dt = if let Some(time) = self.resources.get_mut::<Time>() {
            time.tick();
            while time.consume_fixed_step() {}
            time.delta_seconds()
        } else {
            0.0
        };

        if self.runtime.is_running() {
            self.sim_elapsed += dt;
        }
        let elapsed = self.sim_elapsed;

        let (
            should_exit,
            should_save,
            should_load,
            should_jump_2d,
            toggle_lighting_2d,
            toggle_skybox_3d,
            toggle_pp,
            toggle_proj_3d,
            rmb_down,
            lmb_pan_delta,
            wasd_x,
            wasd_y,
            arrow_x,
            arrow_y,
            qe_axis,
            key_zoom,
            scroll_zoom,
            right_drag_delta,
            middle_drag_delta,
        ) = match (
            self.resources.get::<ActionMap>(),
            self.resources.get::<InputState>(),
        ) {
            (Some(actions), Some(input)) => {
                let rmb = input.is_mouse_down(MouseButton::Right);
                let lmb_pan = if self.ui_state.active_tool == EditorTool::Pan
                    && input.is_mouse_down(MouseButton::Left)
                    && self.ui_state.viewport_hovered
                    && self.ui_state.gizmo_drag.is_none()
                    && self.ui_state.dragging_asset.is_none()
                {
                    input.mouse_delta()
                } else {
                    Vec2::ZERO
                };
                (
                    actions.is_action_just_pressed(ACTION_EXIT, input),
                    actions.is_action_just_pressed(ACTION_SAVE_SCENE, input),
                    actions.is_action_just_pressed(ACTION_LOAD_SCENE, input),
                    actions.is_action_just_pressed(ACTION_JUMP_2D, input),
                    actions.is_action_just_pressed(ACTION_TOGGLE_LIGHTING_2D, input),
                    actions.is_action_just_pressed(ACTION_TOGGLE_SKYBOX_3D, input),
                    actions.is_action_just_pressed(ACTION_TOGGLE_PIXEL_PERFECT, input),
                    actions.is_action_just_pressed(ACTION_TOGGLE_PROJECTION_3D, input),
                    rmb,
                    lmb_pan,
                    input.key_axis(KeyCode::A, KeyCode::D),
                    input.key_axis(KeyCode::S, KeyCode::W),
                    input.key_axis(KeyCode::ArrowLeft, KeyCode::ArrowRight),
                    input.key_axis(KeyCode::ArrowDown, KeyCode::ArrowUp),
                    input.key_axis(KeyCode::Q, KeyCode::E),
                    input.key_axis(KeyCode::Minus, KeyCode::Equal),
                    input.scroll_delta().y,
                    if rmb { input.mouse_delta() } else { Vec2::ZERO },
                    if input.is_mouse_down(MouseButton::Middle) {
                        input.mouse_delta()
                    } else {
                        Vec2::ZERO
                    },
                )
            }
            _ => (
                false,
                false,
                false,
                false,
                false,
                false,
                false,
                false,
                false,
                Vec2::ZERO,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                Vec2::ZERO,
                Vec2::ZERO,
            ),
        };

        if should_exit && !self.ui_state.script_editor_active && !self.ui_state.show_project_hub {
            info!("Exit action triggered (Esc); closing RustForge Engine window");
            event_loop.exit();
            return false;
        }

        if should_save {
            self.save_scene_to_default_path();
        }
        if should_load {
            self.load_scene_from_default_path();
        }

        // Camera WASD / QE movement ONLY while Right Mouse Button is held (Unity flythrough!)
        let cam_wasd_x = if rmb_down { wasd_x } else { 0.0 };
        let cam_wasd_y = if rmb_down { wasd_y } else { 0.0 };
        let cam_qe = if rmb_down { qe_axis } else { 0.0 };
        let pan_drag_delta = middle_drag_delta + lmb_pan_delta;

        match self.active_workspace {
            WorkspaceMode::Mode2D => {
                let pan_dir = Vec2::new(
                    (cam_wasd_x + arrow_x).clamp(-1.0, 1.0),
                    (cam_wasd_y + arrow_y).clamp(-1.0, 1.0),
                );
                if pan_dir.length_squared() > 0.0 {
                    let speed = 320.0 / self.camera_2d.zoom.max(0.25);
                    self.camera_2d.pan(pan_dir.normalize() * speed * dt);
                }
                if pan_drag_delta.length_squared() > 0.0 {
                    let inv_zoom = 1.0 / self.camera_2d.zoom.max(0.05);
                    self.camera_2d.pan(Vec2::new(
                        -pan_drag_delta.x * inv_zoom,
                        pan_drag_delta.y * inv_zoom,
                    ));
                }
                let zoom_input = scroll_zoom * 0.15 + key_zoom * dt * 1.5;
                if zoom_input.abs() > f32::EPSILON {
                    self.camera_2d.zoom_by((1.0 + zoom_input).max(0.1));
                }
                if toggle_pp {
                    self.camera_2d.pixel_perfect = !self.camera_2d.pixel_perfect;
                    info!(
                        pixel_perfect = self.camera_2d.pixel_perfect,
                        "Toggled 2D pixel-perfect camera snapping (P)"
                    );
                    self.update_window_title();
                }
                if toggle_lighting_2d {
                    self.lighting_2d_enabled = !self.lighting_2d_enabled;
                    info!(
                        lighting_2d = self.lighting_2d_enabled,
                        "Toggled 2D dynamic lighting (L)"
                    );
                    self.update_window_title();
                }

                // Jump impulse on Space for the Rapier2D Slime (+ jump.wav SFX)!
                if should_jump_2d {
                    self.trigger_physics_impulse(wasd_x);
                }

                // Step Rapier2D physics & 2D animations while simulation is Playing.
                // Step isolated GameRuntime in 2D Play Mode (never mutates `self.scene`!)
                if self.runtime.is_running() {
                    let runtime_input = RuntimeInput {
                        move_x: wasd_x,
                        move_y: wasd_y,
                        jump_just_pressed: false,
                    };
                    let report =
                        self.runtime
                            .step(dt, runtime_input, WorkspaceMode::Mode2D);
                    self.fixed_ticks = self.fixed_ticks.saturating_add(u64::from(report.fixed_steps));
                    if let Some(land_pos) = report.landed_2d_pos {
                        let prev = self.particles_2d.position;
                        self.particles_2d.position = land_pos - Vec2::new(0.0, 22.0);
                        self.particles_2d.emit_burst(8);
                        self.particles_2d.position = prev;
                    }
                    let rt_elapsed = report.elapsed_seconds;
                    if let Some(rt_scene) = self.runtime.scene_mut() {
                        let motions: Vec<_> = rt_scene
                            .world
                            .query::<PreviewMotion2D>()
                            .into_iter()
                            .map(|(e, &m)| (e, m))
                            .collect();
                        for (entity, motion) in motions {
                            if let Some(transform) =
                                rt_scene.world.get_component_mut::<Transform>(entity)
                            {
                                let y_offset = (rt_elapsed * motion.bob_speed + motion.phase).sin()
                                    * motion.bob_amplitude;
                                transform.translation = Vec3::new(
                                    motion.base_position.x,
                                    motion.base_position.y + y_offset,
                                    0.0,
                                );
                                if motion.spin_speed.abs() > 0.0 {
                                    transform.rotation = Quat::from_rotation_z(
                                        (rt_elapsed * motion.spin_speed).sin() * 0.2,
                                    );
                                }
                            }
                        }
                    }
                    self.particles_2d.update(dt);
                }

                // Always reflect 2D SpriteAnimator UV state on whichever scene is active
                let active_2d = self.runtime.scene_mut().unwrap_or(&mut self.scene);
                let anim_updates: Vec<_> = active_2d
                    .world
                    .query::<SpriteAnimator>()
                    .into_iter()
                    .filter_map(|(e, anim)| anim.current_tile_index().map(|idx| (e, idx)))
                    .collect();
                for (entity, tile_idx) in anim_updates {
                    if let Ok(uv) = self.sprite_sheet.uv_rect(tile_idx) {
                        if let Some(sprite) = active_2d.world.get_component_mut::<Sprite>(entity) {
                            sprite.uv_rect = uv;
                        }
                    }
                }

                // Update dynamic 2D lighting (following runtime Slime or editor Slime + torch).
                if let Some(renderer_2d) = self.renderer_2d.as_mut() {
                    if self.lighting_2d_enabled {
                        let slime_pos = if self.runtime.is_active() {
                            self.runtime.slime_position().unwrap_or(SLIME_SPAWN_POS)
                        } else {
                            self.slime_entity
                                .and_then(|e| self.scene.world.get_component::<Transform>(e))
                                .map_or(SLIME_SPAWN_POS, |t| Vec2::new(t.translation.x, t.translation.y))
                        };
                        let light_time = if self.runtime.is_active() {
                            self.runtime.elapsed_seconds()
                        } else {
                            elapsed
                        };
                        let mut lighting = Lighting2D::moody(0.38);
                        lighting.lights.push(PointLight2D::new(
                            slime_pos,
                            Color::rgb(0.32, 0.95, 0.68),
                            1.35,
                            290.0,
                        ));
                        lighting.lights.push(PointLight2D::new(
                            Vec2::new(175.0 + (light_time * 1.3).sin() * 24.0, 82.0),
                            Color::rgb(1.0, 0.72, 0.30),
                            1.45,
                            310.0,
                        ));
                        lighting.lights.push(PointLight2D::new(
                            Vec2::new(-170.0, 48.0),
                            Color::rgb(0.30, 0.78, 1.0),
                            1.10,
                            240.0,
                        ));
                        renderer_2d.set_lighting(lighting);
                    } else {
                        renderer_2d.set_lighting(Lighting2D::unlit());
                    }
                }
            }
            WorkspaceMode::Mode3D => {
                let mut d_yaw = -arrow_x * 1.5 * dt;
                let mut d_pitch = arrow_y * 1.2 * dt;
                if right_drag_delta.length_squared() > 0.0 {
                    d_yaw -= right_drag_delta.x * 0.006;
                    d_pitch += right_drag_delta.y * 0.006;
                }
                if d_yaw.abs() > 0.0 || d_pitch.abs() > 0.0 {
                    self.camera_3d.orbit(d_yaw, d_pitch);
                }

                // WASD moves camera ONLY while Right Mouse Button is held (Unity flythrough)
                if cam_wasd_x.abs() > 0.0 || cam_wasd_y.abs() > 0.0 {
                    let pan_speed = (self.camera_3d.distance * 0.65).max(2.0);
                    self.camera_3d
                        .pan_ground(cam_wasd_x * pan_speed * dt, cam_wasd_y * pan_speed * dt);
                }
                if cam_qe.abs() > 0.0 {
                    let lift_speed = (self.camera_3d.distance * 0.55).max(1.8);
                    self.camera_3d.target.y += cam_qe * lift_speed * dt;
                }
                if pan_drag_delta.length_squared() > 0.0 {
                    let pan_scale = (self.camera_3d.distance * 0.0018).max(0.004);
                    self.camera_3d.pan_ground(
                        -pan_drag_delta.x * pan_scale,
                        pan_drag_delta.y * pan_scale,
                    );
                }

                let zoom_delta = scroll_zoom * 0.12 + key_zoom * dt * 1.4;
                if zoom_delta.abs() > f32::EPSILON {
                    self.camera_3d.zoom((1.0 - zoom_delta).clamp(0.5, 2.0));
                }

                if toggle_proj_3d {
                    self.camera_3d.toggle_projection();
                    info!(
                        orthographic = self.camera_3d.is_orthographic(),
                        "Toggled 3D camera projection (O)"
                    );
                    self.update_window_title();
                }

                if toggle_skybox_3d {
                    if let Some(renderer_3d) = self.renderer_3d.as_mut() {
                        let next = !renderer_3d.skybox_enabled();
                        renderer_3d.set_skybox_enabled(next);
                        info!(skybox = next, "Toggled 3D procedural skybox (B)");
                    }
                    self.update_window_title();
                }

                if should_jump_2d {
                    self.trigger_physics_impulse(0.0);
                }

                // Step isolated GameRuntime in 3D Play Mode (never mutates `self.scene`!)
                if self.runtime.is_running() {
                    let report =
                        self.runtime
                            .step(dt, RuntimeInput::default(), WorkspaceMode::Mode3D);
                    self.fixed_ticks = self.fixed_ticks.saturating_add(u64::from(report.fixed_steps));
                    let rt_elapsed = report.elapsed_seconds;

                    // Gently sweep warm studio SpotLight across the center 3D objects
                    let sweep = (rt_elapsed * 0.6).sin() * 1.4;
                    self.lighting_3d.spot.direction =
                        (Vec3::new(sweep, 0.5, 0.0) - self.lighting_3d.spot.position).normalize();

                    if let Some(rt_scene) = self.runtime.scene_mut() {
                        let motions: Vec<_> = rt_scene
                            .world
                            .query::<PreviewMotion3D>()
                            .into_iter()
                            .map(|(e, &m)| (e, m))
                            .collect();
                        for (entity, motion) in motions {
                            match motion {
                                PreviewMotion3D::Spin {
                                    base_position,
                                    yaw_speed,
                                    pitch_speed,
                                } => {
                                    if let Some(transform) =
                                        rt_scene.world.get_component_mut::<Transform>(entity)
                                    {
                                        transform.translation = base_position
                                            + Vec3::new(0.0, (rt_elapsed * 1.6).sin() * 0.12, 0.0);
                                        transform.rotation =
                                            Quat::from_rotation_y(rt_elapsed * yaw_speed)
                                                * Quat::from_rotation_x(rt_elapsed * pitch_speed);
                                    }
                                }
                                PreviewMotion3D::Orbit {
                                    center,
                                    radius,
                                    speed,
                                    phase,
                                } => {
                                    let angle = rt_elapsed * speed + phase;
                                    let pos = center
                                        + Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius);
                                    if let Some(transform) =
                                        rt_scene.world.get_component_mut::<Transform>(entity)
                                    {
                                        transform.translation = pos;
                                    }
                                }
                            }
                        }
                    }
                } else {
                    // In Edit/Paused mode, still apply scrubbed SkeletalAnimator poses live
                    let active_3d = self.runtime.scene_mut().unwrap_or(&mut self.scene);
                    let skel_poses: Vec<(Entity, Transform)> = active_3d
                        .world
                        .query_two::<Skeleton, SkeletalAnimator>()
                        .into_iter()
                        .filter_map(|(entity, skeleton, animator)| {
                            animator
                                .sample_local_poses(skeleton)
                                .first()
                                .copied()
                                .map(|root_pose| (entity, root_pose))
                        })
                        .collect();
                    for (entity, pose) in skel_poses {
                        active_3d.world.insert_component(entity, pose);
                    }
                }
            }
        }

        // Step user ForgeScript (.rf) behaviors during Play Mode!
        if self.runtime.is_running() {
            let script_cmds = if let Some(input) = self.resources.get::<InputState>() {
                self.runtime.step_scripts(dt, input)
            } else {
                Vec::new()
            };
            for cmd in script_cmds {
                if let ScriptCommand::PlaySound { path, volume } = cmd {
                    let proj_path = self.project.root_dir.join(&path);
                    let target = if proj_path.exists() {
                        proj_path
                    } else {
                        std::path::PathBuf::from(&path)
                    };
                    let _ = self.audio.play_file(&target, volume, false);
                }
            }
        }

        // Propagate parent-child transforms into GlobalTransform on the active scene.
        let active_scene = self.runtime.scene_mut().unwrap_or(&mut self.scene);
        active_scene.update_global_transforms();

        // Sync 3D PointLight world position from its propagated GlobalTransform.
        for (entity, tag) in active_scene.world.query::<Tag>() {
            if tag.as_str() == "PointLightMarker" {
                if let Some(global) = active_scene.world.world_transform_of(entity) {
                    self.lighting_3d.point.position = global.translation;
                }
            }
        }

        true
    }

    fn end_frame_input(&mut self) {
        if let Some(input) = self.resources.get_mut::<InputState>() {
            input.begin_frame();
        }
    }
}

impl ApplicationHandler for WindowRunner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let attrs = WindowAttributes::default()
            .with_title(self.formatted_window_title())
            .with_inner_size(LogicalSize::new(
                f64::from(self.options.config.window_width),
                f64::from(self.options.config.window_height),
            ))
            .with_resizable(true);

        let window = match event_loop.create_window(attrs) {
            Ok(window) => Arc::new(window),
            Err(err) => {
                error!("Failed to create native window: {err}");
                self.fatal_error = Some(EditorError::EventLoop(EventLoopError::Os(err)));
                event_loop.exit();
                return;
            }
        };

        let physical_size = window.inner_size();
        let width = physical_size.width.max(1);
        let height = physical_size.height.max(1);
        let clear_color = clear_color_for_workspace(self.active_workspace);

        match GpuContext::new_blocking(Arc::clone(&window), width, height, clear_color) {
            Ok(gpu) => {
                self.camera_2d.set_viewport_size(width, height);
                self.camera_3d.set_viewport_size(width, height);
                self.init_renderers_and_scenes(&gpu);
                let egui_host = EguiHost::new(window.as_ref(), &gpu);
                if let Some(scale) = self.options.ui_scale_override {
                    egui_host.ctx.set_zoom_factor(scale);
                }
                if let Some(time) = self.resources.get_mut::<Time>() {
                    time.reset();
                }
                info!(
                    width,
                    height,
                    adapter = %gpu.adapter_info().name,
                    backend = ?gpu.adapter_info().backend,
                    workspace = %self.active_workspace,
                    scene = %self.scene.name,
                    entities = self.scene.entity_count(),
                    "Native Visual Editor (egui), GPU, 2D & 3D systems ready"
                );
                window.request_redraw();
                self.egui = Some(egui_host);
                self.gpu = Some(gpu);
                self.window = Some(window);
            }
            Err(err) => {
                error!("Failed to initialize GPU rendering context: {err}");
                self.fatal_error = Some(EditorError::Renderer(err));
                event_loop.exit();
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        if window.id() != window_id {
            return;
        }

        // Route window events to `egui` first, while still allowing viewport camera/shortcuts
        // when the pointer is over the live Scene Viewport and no text field is focused.
        let mut wants_keyboard = false;
        let mut egui_consumed = false;
        if let Some(egui_host) = self.egui.as_mut() {
            let response = egui_host.state.on_window_event(window.as_ref(), &event);
            egui_consumed = response.consumed;
            wants_keyboard = egui_host.ctx.wants_keyboard_input();
        }

        let forward_to_scene_input = match &event {
            WindowEvent::KeyboardInput { event: key_ev, .. } => {
                key_ev.state == ElementState::Released || !wants_keyboard
            }
            WindowEvent::MouseInput { state, .. } => {
                *state == ElementState::Released || self.ui_state.viewport_hovered
            }
            WindowEvent::MouseWheel { .. } => self.ui_state.viewport_hovered,
            WindowEvent::CursorMoved { .. } => self.ui_state.viewport_hovered || !egui_consumed,
            _ => !egui_consumed,
        };

        if forward_to_scene_input {
            if let Some(input) = self.resources.get_mut::<InputState>() {
                handle_window_input_event(input, &event);
            }
        }

        match event {
            WindowEvent::CloseRequested => {
                info!("Window close requested; exiting main loop");
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    if gpu.resize(new_size.width, new_size.height) {
                        if let Some(win) = self.window.as_ref() {
                            win.request_redraw();
                        }
                    }
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                let new_size = window.inner_size();
                if let Some(gpu) = self.gpu.as_mut() {
                    let _ = gpu.resize(new_size.width, new_size.height);
                }
                window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                let frame_start = Instant::now();
                let update_start = Instant::now();
                if !self.process_frame_core(event_loop) {
                    self.end_frame_input();
                    return;
                }
                let update_ms = update_start.elapsed().as_secs_f32() * 1000.0;

                // Step 1: Run native `egui` desktop UI layout and capture user interactions.
                let ui_start = Instant::now();
                let stats = self.build_viewport_stats();
                let egui_output = if let (Some(window), Some(egui_host)) =
                    (self.window.as_ref(), self.egui.as_mut())
                {
                    let raw_input = egui_host.state.take_egui_input(window.as_ref());
                    let viewport_tex_id = egui_host.viewport_tex_id;
                    let active_scene = self.runtime.scene_mut().unwrap_or(&mut self.scene);
                    let full_output = egui_host.ctx.run(raw_input, |ctx| {
                        draw_editor_ui(
                            ctx,
                            &mut self.ui_state,
                            active_scene,
                            &mut self.project,
                            &mut self.asset_manager,
                            &self.history,
                            &self.profiler,
                            &self.camera_2d,
                            &self.camera_3d,
                            viewport_tex_id,
                            &stats,
                            self.info,
                        );
                    });
                    egui_host
                        .state
                        .handle_platform_output(window.as_ref(), full_output.platform_output);
                    Some((
                        egui_host
                            .ctx
                            .tessellate(full_output.shapes, full_output.pixels_per_point),
                        full_output.textures_delta,
                        full_output.pixels_per_point,
                    ))
                } else {
                    None
                };

                // Step 2: Execute any queued UI actions (create/delete/edit/play/workspace/spawn).
                self.execute_editor_actions(event_loop);
                if self.ui_state.layout_dirty {
                    self.ui_state.layout_dirty = false;
                    if self.options.max_frames.is_none() {
                        let _ = save_dock_layout(&self.ui_state.dock_state, DEFAULT_LAYOUT_PATH);
                    }
                }
                // Keep OS window title bar synchronized with Hub / Script / 2D / 3D mode
                self.update_window_title();
                let ui_ms = ui_start.elapsed().as_secs_f32() * 1000.0;

                let render_start = Instant::now();

                // Step 3: Keep the offscreen Scene Viewport texture, cameras, and 3D depth buffer
                // synchronized with the exact live Scene Viewport panel dimensions.
                let (vp_w, vp_h) = self.ui_state.viewport_physical_size;
                if let (Some(gpu), Some(egui_host)) = (self.gpu.as_ref(), self.egui.as_mut()) {
                    if egui_host.sync_viewport_size(gpu.device(), vp_w, vp_h) {
                        let (actual_w, actual_h) = egui_host.viewport.size();
                        self.camera_2d.set_viewport_size(actual_w, actual_h);
                        self.camera_3d.set_viewport_size(actual_w, actual_h);
                        if let Some(renderer_3d) = self.renderer_3d.as_mut() {
                            renderer_3d.resize(gpu.device(), actual_w, actual_h);
                        }
                    }
                }

                let Some(gpu) = self.gpu.as_ref() else {
                    self.end_frame_input();
                    return;
                };

                // Step 4: Prepare the active 2D or 3D scene pass and submit both the offscreen
                // Scene Viewport pass and the native `egui` UI pass in a single swapchain frame.
                let active_workspace = self.active_workspace;
                let clear_color = clear_color_for_workspace(active_workspace);

                let render_scene = self.runtime.scene().unwrap_or(&self.scene);
                match active_workspace {
                    WorkspaceMode::Mode2D => {
                        if let (Some(renderer_2d), Some(assets)) =
                            (self.renderer_2d.as_mut(), self.builtin_assets)
                        {
                            renderer_2d.begin_frame();
                            self.tilemap_2d
                                .draw(renderer_2d, assets.tileset_2d, &self.tileset_sheet);
                            for (entity, global, sprite) in
                                render_scene.world.query_two::<GlobalTransform, Sprite>()
                            {
                                let is_active = render_scene
                                    .world
                                    .get_component::<Active>(entity)
                                    .is_none_or(|a| a.0);
                                if is_active {
                                    renderer_2d.draw_sprite(global.transform(), *sprite);
                                }
                            }
                            self.particles_2d.draw(renderer_2d, assets.white_2d);
                            renderer_2d.prepare(gpu.device(), gpu.queue(), &self.camera_2d);
                        }
                    }
                    WorkspaceMode::Mode3D => {
                        if self.runtime.is_running() {
                            if let Some(rt_scene) = self.runtime.scene() {
                                if let Some((fps_entity, _)) = rt_scene
                                    .world
                                    .query::<Tag>()
                                    .into_iter()
                                    .find(|(_, tag)| tag.as_str() == "FpsPlayer")
                                {
                                    if let Some(global) =
                                        rt_scene.world.world_transform_of(fps_entity)
                                    {
                                        let yaw = global.euler_degrees().y.to_radians();
                                        let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
                                        self.camera_3d.yaw_radians = yaw;
                                        self.camera_3d.pitch_radians = 0.04;
                                        self.camera_3d.distance = 1.4;
                                        self.camera_3d.target = global.translation + fwd * 1.4;
                                    }
                                }
                            }
                        }
                        if let Some(renderer_3d) = self.renderer_3d.as_mut() {
                            renderer_3d.begin_frame();
                            for (entity, global, mesh_renderer) in
                                render_scene.world.query_two::<GlobalTransform, MeshRenderer3D>()
                            {
                                let is_active = render_scene
                                    .world
                                    .get_component::<Active>(entity)
                                    .is_none_or(|a| a.0);
                                if is_active && mesh_renderer.visible {
                                    renderer_3d.draw_mesh(
                                        global.transform(),
                                        mesh_renderer.mesh,
                                        mesh_renderer.material,
                                    );
                                }
                            }
                            renderer_3d.prepare(
                                gpu.device(),
                                gpu.queue(),
                                &self.camera_3d,
                                &self.lighting_3d,
                            );
                        }
                    }
                }

                let render_result = if let (Some(egui_host), Some((paint_jobs, textures_delta, pixels_per_point))) =
                    (self.egui.as_mut(), egui_output)
                {
                    let (surf_w, surf_h) = gpu.size();
                    let screen_descriptor = egui_wgpu::ScreenDescriptor {
                        size_in_pixels: [surf_w.max(1), surf_h.max(1)],
                        pixels_per_point,
                    };

                    for (id, image_delta) in &textures_delta.set {
                        egui_host.renderer.update_texture(
                            gpu.device(),
                            gpu.queue(),
                            *id,
                            image_delta,
                        );
                    }

                    let renderer_2d = self.renderer_2d.as_ref();
                    let renderer_3d = self.renderer_3d.as_ref();

                    let res = gpu.submit_frame(|device, queue, encoder, swapchain_view| {
                        // Pass 1: Render 2D or 3D scene into the offscreen Scene Viewport texture
                        match active_workspace {
                            WorkspaceMode::Mode2D => {
                                egui_host
                                    .viewport
                                    .render_pass(encoder, clear_color, None, |pass| {
                                        if let Some(r2d) = renderer_2d {
                                            r2d.render(pass);
                                        }
                                    });
                            }
                            WorkspaceMode::Mode3D => {
                                if let Some(r3d) = renderer_3d {
                                    r3d.render_shadow_pass(encoder);
                                }
                                let depth_view = renderer_3d.map(Renderer3D::depth_view);
                                egui_host.viewport.render_pass(
                                    encoder,
                                    clear_color,
                                    depth_view,
                                    |pass| {
                                        if let Some(r3d) = renderer_3d {
                                            r3d.render(pass);
                                        }
                                    },
                                );
                            }
                        }

                        // Pass 2: Upload egui vertex/index buffers and draw the full editor UI
                        let extra_cmds = egui_host.renderer.update_buffers(
                            device,
                            queue,
                            encoder,
                            &paint_jobs,
                            &screen_descriptor,
                        );

                        {
                            let pass = encoder.begin_render_pass(
                                &rustforge_renderer::wgpu::RenderPassDescriptor {
                                    label: Some("RustForge Editor UI Pass"),
                                    color_attachments: &[Some(
                                        rustforge_renderer::wgpu::RenderPassColorAttachment {
                                            view: swapchain_view,
                                            resolve_target: None,
                                            ops: rustforge_renderer::wgpu::Operations {
                                                load: rustforge_renderer::wgpu::LoadOp::Clear(
                                                    rustforge_renderer::wgpu::Color {
                                                        r: 0.08,
                                                        g: 0.09,
                                                        b: 0.11,
                                                        a: 1.0,
                                                    },
                                                ),
                                                store: rustforge_renderer::wgpu::StoreOp::Store,
                                            },
                                        },
                                    )],
                                    depth_stencil_attachment: None,
                                    timestamp_writes: None,
                                    occlusion_query_set: None,
                                },
                            );
                            let mut pass = pass.forget_lifetime();
                            egui_host.renderer.render(
                                &mut pass,
                                &paint_jobs,
                                &screen_descriptor,
                            );
                        }

                        extra_cmds
                    });

                    for id in &textures_delta.free {
                        egui_host.renderer.free_texture(id);
                    }
                    res
                } else {
                    gpu.render_clear_frame()
                };

                match render_result {
                    Ok(()) => {
                        let render_ms = render_start.elapsed().as_secs_f32() * 1000.0;
                        let total_ms = frame_start.elapsed().as_secs_f32() * 1000.0;
                        self.profiler.push(FrameSample {
                            total_ms,
                            update_ms,
                            ui_ms,
                            render_ms,
                        });
                        self.frames_rendered += 1;
                        if let Some(max_frames) = self.options.max_frames {
                            if self.frames_rendered >= max_frames {
                                info!(
                                    frames_rendered = self.frames_rendered,
                                    "Reached --max-frames limit; exiting cleanly"
                                );
                                event_loop.exit();
                            }
                        }
                    }
                    Err(RendererError::SurfaceAcquire(
                        SurfaceError::Lost | SurfaceError::Outdated,
                    )) => {
                        warn!("Swapchain surface lost or outdated; reconfiguring");
                        gpu.reconfigure();
                    }
                    Err(RendererError::SurfaceAcquire(SurfaceError::Timeout)) => {
                        warn!("Swapchain frame acquisition timed out; skipping frame");
                    }
                    Err(RendererError::SurfaceAcquire(SurfaceError::OutOfMemory)) => {
                        error!("GPU reported out of memory; shutting down");
                        self.fatal_error =
                            Some(EditorError::Renderer(RendererError::SurfaceAcquire(
                                SurfaceError::OutOfMemory,
                            )));
                        event_loop.exit();
                    }
                    Err(err) => {
                        error!("Render frame failed: {err}");
                        self.fatal_error = Some(EditorError::Renderer(err));
                        event_loop.exit();
                    }
                }

                self.end_frame_input();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructs_editor_app_with_default_options() {
        let app = EditorApp::new(LaunchOptions::default()).expect("valid default options");
        assert_eq!(app.config().window_width, 1280);
        assert_eq!(app.config().window_height, 720);
        assert_eq!(app.options().max_frames, None);
    }

    #[test]
    fn rejects_invalid_config_on_construction() {
        let mut options = LaunchOptions::default();
        options.config.window_height = 0;
        assert!(EditorApp::new(options).is_err());
    }

    #[test]
    fn maps_workspace_modes_to_distinct_clear_colors() {
        assert_eq!(
            clear_color_for_workspace(WorkspaceMode::Mode2D),
            ClearColor::EDITOR_DARK_2D
        );
        assert_eq!(
            clear_color_for_workspace(WorkspaceMode::Mode3D),
            ClearColor::EDITOR_DARK_3D
        );
    }

    #[test]
    fn bootstrap_world_contains_main_camera_entity() {
        let world = create_bootstrap_world();
        assert_eq!(world.entity_count(), 1);
        let cameras = world.query_two::<Name, Transform>();
        assert_eq!(cameras.len(), 1);
        assert_eq!(cameras[0].1.as_str(), "Main Camera");
    }

    #[test]
    fn default_actions_bind_save_load_jump_and_lighting() {
        let actions = default_editor_actions();
        let mut input = InputState::new();
        input.on_key_pressed(KeyCode::F5);
        input.on_key_pressed(KeyCode::F9);
        input.on_key_pressed(KeyCode::Space);
        input.on_key_pressed(KeyCode::L);
        assert!(actions.is_action_just_pressed(ACTION_SAVE_SCENE, &input));
        assert!(actions.is_action_just_pressed(ACTION_LOAD_SCENE, &input));
        assert!(actions.is_action_just_pressed(ACTION_JUMP_2D, &input));
        assert!(actions.is_action_just_pressed(ACTION_TOGGLE_LIGHTING_2D, &input));
        assert!(!actions.is_action_just_pressed(ACTION_EXIT, &input));
    }

    #[test]
    fn default_editor_scene_round_trips_through_ron_preserving_hierarchy() {
        let scene = create_default_editor_scene(WorkspaceMode::Mode3D);
        // 2 (cam+sun) + 5 (2D sprites) + 9 (3D meshes incl. Satellite Moon, Physics Sphere, GLB Pyramid) = 16 entities
        assert_eq!(scene.entity_count(), 16);
        assert_eq!(scene.world.query::<SpriteComponent2D>().len(), 5);
        assert_eq!(scene.world.query::<MeshComponent3D>().len(), 9);

        let ron = scene.to_ron_string().expect("serialize default scene");
        let reloaded = Scene::from_ron_str(&ron).expect("deserialize default scene");
        assert_eq!(reloaded.to_document(), scene.to_document());
    }

    #[test]
    fn default_2d_tilemap_has_solid_ground_and_decor_layers() {
        let map = create_default_2d_tilemap();
        assert_eq!(map.layers.len(), 2);
        assert!(map.total_tile_count() >= 30);
        assert!(map.solid_tile_colliders().len() >= 30);
    }
}
