//! Standalone RustForge Game Player executable (`rustforge-player.exe`).
//!
//! Runs exported RustForge games directly from an exported bundle directory containing
//! `rustforge.ron`, `scenes/`, and `assets/` — with zero editor UI overhead.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use rustforge_assets::{AssetManager, ImageData, ModelData, SpriteSheet};
use rustforge_audio::AudioEngine;
use rustforge_core::{
    Color, LogLevel, Time, Vec2, WorkspaceMode, init_logging,
};
use rustforge_input::{InputState, KeyCode, MouseButton};
use rustforge_project::{PROJECT_MANIFEST_FILENAME, ProjectManifest};
use rustforge_renderer::wgpu::SurfaceError;
use rustforge_renderer::{ClearColor, GpuContext, RendererError};
use rustforge_renderer_2d::{
    Camera2D, Lighting2D, PointLight2D, Renderer2D, Sprite, TextureFilter, TileCell, Tilemap2D,
};
use rustforge_renderer_3d::{
    Camera3D, Material3D, MeshData, MeshRenderer3D, Renderer3D, SceneLighting,
};
use rustforge_runtime::{GameRuntime, RuntimeInput};
use rustforge_scene::{
    Active, GlobalTransform, MeshComponent3D, Name, Primitive3D, Scene, SpriteComponent2D, Tag,
};
use tracing::{error, info, warn};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton as WinitMouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode as WinitKeyCode, PhysicalKey};
use winit::window::{Window, WindowAttributes, WindowId};

struct PlayerArgs {
    bundle_dir: PathBuf,
    max_frames: Option<u64>,
}

fn parse_player_args() -> PlayerArgs {
    let default_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    let mut bundle_dir = default_dir;
    let mut max_frames = None;
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--project" => {
                if let Some(dir) = args.next() {
                    bundle_dir = PathBuf::from(dir);
                }
            }
            "--max-frames" => {
                if let Some(raw) = args.next() {
                    max_frames = raw.parse::<u64>().ok();
                }
            }
            _ => {}
        }
    }

    PlayerArgs {
        bundle_dir,
        max_frames,
    }
}

struct StandalonePlayer {
    bundle_dir: PathBuf,
    manifest: ProjectManifest,
    workspace: WorkspaceMode,
    max_frames: Option<u64>,
    window: Option<Arc<Window>>,
    gpu: Option<GpuContext<'static>>,
    renderer_2d: Option<Renderer2D>,
    renderer_3d: Option<Renderer3D>,
    tileset_tex_2d: Option<rustforge_renderer_2d::TextureHandle>,
    tileset_sheet: SpriteSheet,
    tilemap_2d: Tilemap2D,
    camera_2d: Camera2D,
    camera_3d: Camera3D,
    lighting_3d: SceneLighting,
    asset_manager: AssetManager,
    audio: AudioEngine,
    runtime: GameRuntime,
    input: InputState,
    time: Time,
    frames_rendered: u64,
}

impl StandalonePlayer {
    fn new(args: PlayerArgs) -> Result<Self, String> {
        let manifest_path = args.bundle_dir.join(PROJECT_MANIFEST_FILENAME);
        let manifest = ProjectManifest::load_from_file(&manifest_path).map_err(|err| {
            format!(
                "Could not load project manifest '{}': {err}",
                manifest_path.display()
            )
        })?;

        let scene_path = args.bundle_dir.join(&manifest.settings.startup_scene);
        let editor_scene = Scene::load_from_file(&scene_path).map_err(|err| {
            format!(
                "Could not load startup scene '{}': {err}",
                scene_path.display()
            )
        })?;

        let tilemap_2d = build_default_tilemap();
        let tileset_sheet = SpriteSheet::from_grid(64, 64, 2, 2).expect("valid 2x2 tileset");

        let mut runtime = GameRuntime::new();
        runtime
            .play(&editor_scene, None, &tilemap_2d)
            .map_err(|err| format!("Failed to initialize GameRuntime: {err}"))?;
        let _ = runtime.load_project_scripts(&args.bundle_dir);

        let mut audio = AudioEngine::new();
        audio.set_master_volume(manifest.settings.master_volume);

        let width = manifest.settings.window_width.max(320) as f32;
        let height = manifest.settings.window_height.max(240) as f32;
        let camera_2d = Camera2D::new(width, height);
        let camera_3d = Camera3D {
            aspect_ratio: (width / height).max(0.01),
            ..Camera3D::default()
        };

        let mut asset_manager = AssetManager::new();
        asset_manager.scan_directory(args.bundle_dir.join("assets"));

        Ok(Self {
            bundle_dir: args.bundle_dir,
            workspace: manifest.settings.default_workspace,
            manifest,
            max_frames: args.max_frames,
            window: None,
            gpu: None,
            renderer_2d: None,
            renderer_3d: None,
            tileset_tex_2d: None,
            tileset_sheet,
            tilemap_2d,
            camera_2d,
            camera_3d,
            lighting_3d: SceneLighting::default(),
            asset_manager,
            audio,
            runtime,
            input: InputState::new(),
            time: Time::new(),
            frames_rendered: 0,
        })
    }

    fn resolve_asset_path(&self, rel: &str) -> PathBuf {
        let direct = self.bundle_dir.join(rel);
        if direct.exists() {
            direct
        } else {
            PathBuf::from(rel)
        }
    }

    fn hydrate_gpu(&mut self, gpu: &GpuContext<'static>) {
        let mut r2d = Renderer2D::new(gpu.device(), gpu.queue(), gpu.surface_format());
        let (w, h) = gpu.size();
        let mut r3d = Renderer3D::new(gpu.device(), gpu.queue(), gpu.surface_format(), w, h);

        let backdrop_img =
            ImageData::checkerboard(128, 128, 16, [36, 38, 54, 255], [28, 30, 44, 255]);
        let backdrop_tex = r2d.create_texture(
            gpu.device(),
            gpu.queue(),
            &backdrop_img,
            TextureFilter::Nearest,
            Some("Player 2D Backdrop"),
        );
        let tileset_img =
            ImageData::checkerboard(64, 64, 16, [76, 92, 120, 255], [56, 68, 92, 255]);
        let tileset_tex = r2d.create_texture(
            gpu.device(),
            gpu.queue(),
            &tileset_img,
            TextureFilter::Nearest,
            Some("Player 2D Tileset"),
        );
        self.tileset_tex_2d = Some(tileset_tex);

        let cube = r3d.create_mesh(gpu.device(), &MeshData::cube(1.35), Some("Cube"));
        let sphere = r3d.create_mesh(gpu.device(), &MeshData::uv_sphere(0.65, 28, 18), Some("Sphere"));
        let plane = r3d.create_mesh(
            gpu.device(),
            &MeshData::checkered_plane(12.0, 12.0, 12, 12),
            Some("Plane"),
        );
        let cylinder = r3d.create_mesh(gpu.device(), &MeshData::cylinder(0.55, 1.5, 28), Some("Cylinder"));
        let capsule = r3d.create_mesh(gpu.device(), &MeshData::capsule(0.45, 0.85, 24, 8), Some("Capsule"));
        let white_2d = r2d.white_texture();

        if let Some(mut scene) = self.runtime.scene_mut().map(std::mem::take) {
            let sprites: Vec<_> = scene
                .world
                .query::<SpriteComponent2D>()
                .into_iter()
                .map(|(e, s)| (e, s.clone()))
                .collect();
            for (entity, desc) in sprites {
                if !desc.visible {
                    continue;
                }
                let tex = match desc.texture_asset.as_deref() {
                    Some("builtin://checkerboard_2d") => backdrop_tex,
                    Some(path_str) => {
                        let resolved = self.resolve_asset_path(path_str);
                        self.asset_manager
                            .load_texture(&resolved)
                            .ok()
                            .map(|img| {
                                r2d.create_texture(
                                    gpu.device(),
                                    gpu.queue(),
                                    &img,
                                    TextureFilter::Nearest,
                                    Some(path_str),
                                )
                            })
                            .unwrap_or(white_2d)
                    }
                    None => white_2d,
                };
                let sprite = Sprite::new(tex, desc.size)
                    .with_color(desc.color)
                    .with_uv_rect(desc.uv_rect)
                    .with_layer_order(desc.sorting_layer, desc.z_order)
                    .with_flip(desc.flip_x, desc.flip_y)
                    .with_pivot(desc.pivot);
                scene.world.insert_component(entity, sprite);
            }

            let meshes: Vec<_> = scene
                .world
                .query::<MeshComponent3D>()
                .into_iter()
                .map(|(e, m)| (e, m.clone()))
                .collect();
            for (entity, desc) in meshes {
                let mesh_handle = if let Some(prim) = desc.primitive {
                    Some(match prim {
                        Primitive3D::Cube => cube,
                        Primitive3D::Sphere => sphere,
                        Primitive3D::Plane => plane,
                        Primitive3D::Cylinder => cylinder,
                        Primitive3D::Capsule => capsule,
                    })
                } else if let Some(model_rel) = desc.model_asset.as_deref() {
                    let resolved = self.resolve_asset_path(model_rel);
                    self.asset_manager
                        .load_model(&resolved)
                        .ok()
                        .or_else(|| {
                            ModelData::load_from_slice("Pyramid", &ModelData::build_sample_pyramid_glb())
                                .ok()
                                .map(Arc::new)
                        })
                        .and_then(|model| {
                            model.meshes.first().map(|m| {
                                r3d.create_mesh(
                                    gpu.device(),
                                    &MeshData::from_imported_mesh(m),
                                    Some(&model.name),
                                )
                            })
                        })
                } else {
                    None
                };

                if let Some(mesh_h) = mesh_handle {
                    let is_light = scene
                        .world
                        .get_component::<Tag>(entity)
                        .is_some_and(|t| t.as_str() == "PointLightMarker");
                    let mat_h = r3d.create_material(Material3D {
                        base_color: desc.base_color,
                        roughness: desc.roughness,
                        metallic: desc.metallic,
                        ambient_strength: if is_light { 3.5 } else { 1.0 },
                        albedo_texture: None,
                    });
                    let mut comp = MeshRenderer3D::new(mesh_h, mat_h);
                    comp.visible = desc.visible;
                    scene.world.insert_component(entity, comp);
                }
            }

            scene.update_global_transforms();
            if let Some(slot) = self.runtime.scene_mut() {
                *slot = scene;
            }
        }

        self.renderer_2d = Some(r2d);
        self.renderer_3d = Some(r3d);
    }
}

impl ApplicationHandler for StandalonePlayer {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = WindowAttributes::default()
            .with_title(&self.manifest.settings.window_title)
            .with_inner_size(LogicalSize::new(
                f64::from(self.manifest.settings.window_width),
                f64::from(self.manifest.settings.window_height),
            ))
            .with_resizable(true);

        let Ok(window) = event_loop.create_window(attrs).map(Arc::new) else {
            error!("Standalone player failed to create desktop window");
            event_loop.exit();
            return;
        };

        let size = window.inner_size();
        let clear = match self.workspace {
            WorkspaceMode::Mode2D => ClearColor::EDITOR_DARK_2D,
            WorkspaceMode::Mode3D => ClearColor::EDITOR_DARK_3D,
        };

        match GpuContext::new_blocking(
            Arc::clone(&window),
            size.width.max(1),
            size.height.max(1),
            clear,
        ) {
            Ok(gpu) => {
                self.camera_2d.set_viewport_size(size.width.max(1), size.height.max(1));
                self.camera_3d.set_viewport_size(size.width.max(1), size.height.max(1));
                self.hydrate_gpu(&gpu);
                self.time.reset();
                info!(
                    game = %self.manifest.name,
                    version = %self.manifest.version,
                    workspace = %self.workspace,
                    adapter = %gpu.adapter_info().name,
                    "Standalone RustForge Game Player ready"
                );
                window.request_redraw();
                self.gpu = Some(gpu);
                self.window = Some(window);
            }
            Err(err) => {
                error!("Standalone player GPU initialization failed: {err}");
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

        bridge_basic_input(&mut self.input, &event);

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    if gpu.resize(new_size.width, new_size.height) {
                        self.camera_2d.set_viewport_size(new_size.width, new_size.height);
                        self.camera_3d.set_viewport_size(new_size.width, new_size.height);
                        if let Some(r3d) = self.renderer_3d.as_mut() {
                            r3d.resize(gpu.device(), new_size.width, new_size.height);
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.time.tick();
                let dt = self.time.delta_seconds();

                if self.input.is_key_just_pressed(KeyCode::Escape) {
                    event_loop.exit();
                    return;
                }
                if self.input.is_key_just_pressed(KeyCode::F2) {
                    self.workspace = match self.workspace {
                        WorkspaceMode::Mode2D => WorkspaceMode::Mode3D,
                        WorkspaceMode::Mode3D => WorkspaceMode::Mode2D,
                    };
                }

                // Basic camera navigation in 3D standalone view
                if self.workspace == WorkspaceMode::Mode3D {
                    if self.input.is_mouse_down(MouseButton::Right) {
                        let d = self.input.mouse_delta();
                        self.camera_3d.orbit(-d.x * 0.006, d.y * 0.006);
                    }
                    let scroll = self.input.scroll_delta().y;
                    if scroll.abs() > f32::EPSILON {
                        self.camera_3d.zoom((1.0 - scroll * 0.12).clamp(0.5, 2.0));
                    }
                }

                let rt_input = RuntimeInput::from_input_state(&self.input);
                let report = self.runtime.step(dt, rt_input, self.workspace);
                for cmd in self.runtime.step_scripts(dt, &self.input) {
                    if let rustforge_script::ScriptCommand::PlaySound { path, volume } = cmd {
                        let p = self.resolve_asset_path(&path);
                        let _ = self.audio.play_file(&p, volume, false);
                    }
                }
                if report.jumped_2d {
                    let p = self.resolve_asset_path("assets/audio/jump.wav");
                    let _ = self.audio.play_file(&p, 0.7, false);
                }
                if report.bounced_3d {
                    let p = self.resolve_asset_path("assets/audio/bounce.wav");
                    let _ = self.audio.play_file(&p, 0.7, false);
                }

                // Update 2D lighting
                if let Some(r2d) = self.renderer_2d.as_mut() {
                    let slime_pos = self.runtime.slime_position().unwrap_or(Vec2::ZERO);
                    let mut lighting = Lighting2D::moody(0.45);
                    lighting.lights.push(PointLight2D::new(
                        slime_pos,
                        Color::rgb(0.32, 0.95, 0.68),
                        1.35,
                        290.0,
                    ));
                    r2d.set_lighting(lighting);
                }

                let Some(gpu) = self.gpu.as_ref() else {
                    self.input.begin_frame();
                    return;
                };

                let render_res = match self.workspace {
                    WorkspaceMode::Mode2D => {
                        if let (Some(r2d), Some(scene)) =
                            (self.renderer_2d.as_mut(), self.runtime.scene())
                        {
                            r2d.begin_frame();
                            if let Some(tileset_tex) = self.tileset_tex_2d {
                                self.tilemap_2d.draw(r2d, tileset_tex, &self.tileset_sheet);
                            }
                            for (entity, global, sprite) in
                                scene.world.query_two::<GlobalTransform, Sprite>()
                            {
                                let active = scene
                                    .world
                                    .get_component::<Active>(entity)
                                    .is_none_or(|a| a.0);
                                if active {
                                    r2d.draw_sprite(global.transform(), *sprite);
                                }
                            }
                            r2d.prepare(gpu.device(), gpu.queue(), &self.camera_2d);
                            gpu.render_frame(|pass| r2d.render(pass))
                        } else {
                            gpu.render_clear_frame()
                        }
                    }
                    WorkspaceMode::Mode3D => {
                        if let (Some(r3d), Some(scene)) =
                            (self.renderer_3d.as_mut(), self.runtime.scene())
                        {
                            // Lock 3D camera onto `"FpsPlayer"` rig when present (3D FPS Arena template)
                            if let Some((fps_entity, _)) = scene
                                .world
                                .query::<Tag>()
                                .into_iter()
                                .find(|(_, tag)| tag.as_str() == "FpsPlayer")
                            {
                                if let Some(global) = scene.world.world_transform_of(fps_entity) {
                                    let yaw = global.euler_degrees().y.to_radians();
                                    let fwd = rustforge_core::Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
                                    self.camera_3d.yaw_radians = yaw;
                                    self.camera_3d.pitch_radians = 0.04;
                                    self.camera_3d.distance = 1.4;
                                    self.camera_3d.target = global.translation + fwd * 1.4;
                                }
                            }
                            r3d.begin_frame();
                            for (entity, global, mr) in
                                scene.world.query_two::<GlobalTransform, MeshRenderer3D>()
                            {
                                let active = scene
                                    .world
                                    .get_component::<Active>(entity)
                                    .is_none_or(|a| a.0);
                                if active && mr.visible {
                                    r3d.draw_mesh(global.transform(), mr.mesh, mr.material);
                                }
                            }
                            r3d.prepare(gpu.device(), gpu.queue(), &self.camera_3d, &self.lighting_3d);
                            gpu.render_frame_with_prepass_and_depth(
                                r3d.depth_view(),
                                |enc| r3d.render_shadow_pass(enc),
                                |pass| r3d.render(pass),
                            )
                        } else {
                            gpu.render_clear_frame()
                        }
                    }
                };

                match render_res {
                    Ok(()) => {
                        self.frames_rendered += 1;
                        if let Some(limit) = self.max_frames {
                            if self.frames_rendered >= limit {
                                info!(
                                    frames_rendered = self.frames_rendered,
                                    avg_fps = format_args!("{:.1}", self.time.fps()),
                                    "Standalone player reached --max-frames; exiting cleanly"
                                );
                                event_loop.exit();
                            }
                        }
                    }
                    Err(RendererError::SurfaceAcquire(SurfaceError::Lost | SurfaceError::Outdated)) => {
                        gpu.reconfigure();
                    }
                    Err(err) => {
                        warn!("Standalone frame render error: {err}");
                    }
                }

                self.input.begin_frame();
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

fn build_default_tilemap() -> Tilemap2D {
    let mut tilemap = Tilemap2D::new("Standalone Level", Vec2::splat(48.0));
    let ground = tilemap.add_layer("Ground", 1, true);
    for col in -7..=7 {
        tilemap.paint_tile(ground, col, -4, TileCell::new(0, true));
    }
    tilemap
}

fn bridge_basic_input(input: &mut InputState, event: &WindowEvent) {
    match event {
        WindowEvent::KeyboardInput { event, .. } => {
            if let PhysicalKey::Code(code) = event.physical_key {
                let mapped = match code {
                    WinitKeyCode::KeyW => Some(KeyCode::W),
                    WinitKeyCode::KeyA => Some(KeyCode::A),
                    WinitKeyCode::KeyS => Some(KeyCode::S),
                    WinitKeyCode::KeyD => Some(KeyCode::D),
                    WinitKeyCode::Space => Some(KeyCode::Space),
                    WinitKeyCode::Escape => Some(KeyCode::Escape),
                    WinitKeyCode::F2 => Some(KeyCode::F2),
                    _ => None,
                };
                if let Some(k) = mapped {
                    match event.state {
                        ElementState::Pressed => input.on_key_pressed(k),
                        ElementState::Released => input.on_key_released(k),
                    }
                }
            }
        }
        WindowEvent::MouseInput { state, button, .. } => {
            let mapped = match button {
                WinitMouseButton::Left => Some(MouseButton::Left),
                WinitMouseButton::Right => Some(MouseButton::Right),
                WinitMouseButton::Middle => Some(MouseButton::Middle),
                _ => None,
            };
            if let Some(b) = mapped {
                match state {
                    ElementState::Pressed => input.on_mouse_button_pressed(b),
                    ElementState::Released => input.on_mouse_button_released(b),
                }
            }
        }
        WindowEvent::CursorMoved { position, .. } => {
            input.on_mouse_moved(Vec2::new(position.x as f32, position.y as f32));
        }
        WindowEvent::MouseWheel { delta, .. } => {
            let scroll = match delta {
                MouseScrollDelta::LineDelta(x, y) => Vec2::new(*x, *y),
                MouseScrollDelta::PixelDelta(p) => Vec2::new(p.x as f32 / 32.0, p.y as f32 / 32.0),
            };
            input.on_mouse_wheel(scroll);
        }
        _ => {}
    }
}

fn main() -> ExitCode {
    let _ = init_logging(LogLevel::Info);
    let args = parse_player_args();

    let mut player = match StandalonePlayer::new(args) {
        Ok(p) => p,
        Err(err) => {
            eprintln!("RustForge Player startup error: {err}");
            return ExitCode::FAILURE;
        }
    };

    let Ok(event_loop) = EventLoop::new() else {
        eprintln!("Failed to create event loop");
        return ExitCode::FAILURE;
    };
    event_loop.set_control_flow(ControlFlow::Poll);

    if let Err(err) = event_loop.run_app(&mut player) {
        eprintln!("RustForge Player runtime error: {err}");
        return ExitCode::FAILURE;
    }

    // Ensure `Name` import stays used if scenes log entity info
    let _ = std::any::type_name::<Name>();
    ExitCode::SUCCESS
}
