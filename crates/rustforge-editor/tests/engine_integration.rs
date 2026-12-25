//! End-to-end cross-crate integration test suite exercising all 14 RustForge Engine
//! crates together (Core, Input, Scene, Assets, Animation, Audio, Physics 2D/3D,
//! Renderer 2D/3D CPU pipelines, Runtime, Project, Export, and Editor Undo History).

use std::path::PathBuf;

use rustforge_animation::{
    AnimationClip3D, Keyframe, SkeletalAnimator, Skeleton, SpriteAnimationClip, SpriteAnimator,
    TransformChannel,
};
use rustforge_assets::{AssetManager, ImageData, ModelData};
use rustforge_audio::{AudioEngine, ensure_default_sfx_files};
use rustforge_core::{
    FrameProfiler, FrameSample, Handle, Quat, Transform, Vec2, Vec3, WorkspaceMode,
};
use rustforge_editor::app::{create_default_2d_tilemap, create_default_editor_scene};
use rustforge_editor::history::UndoHistory;
use rustforge_input::{InputState, KeyCode};
use rustforge_physics_2d::{Collider2D, PhysicsWorld2D, RigidBody2D};
use rustforge_physics_3d::{Collider3D, PhysicsWorld3D, RigidBody3D};
use rustforge_project::{ExportOptions, ExportPipeline, ProjectManager, ProjectTemplate};
use rustforge_renderer_2d::{ParticleEmitter2D, Sprite, SpriteBatcher, Texture2D};
use rustforge_renderer_3d::MeshData;
use rustforge_runtime::{GameRuntime, RuntimeInput, RuntimeState};
use rustforge_scene::{GameObjectKind, Name, Scene};

#[test]
fn end_to_end_scene_hierarchy_serialization_and_undo_redo() {
    let mut scene = create_default_editor_scene(WorkspaceMode::Mode3D);
    let initial_count = scene.entity_count();
    assert_eq!(initial_count, 16);

    // Record Undo snapshot before creating a parent-child subtree
    let mut history = UndoHistory::default();
    history.record_before_change("Add Rocket Hierarchy", &scene, Some("Forge Cube".to_owned()));

    let parent = scene.create_object("Rocket Root", GameObjectKind::Cube3D);
    scene
        .world
        .insert_component(parent, Transform::from_xyz(10.0, 2.0, -3.0));
    let child = scene.create_object("Rocket Booster", GameObjectKind::Cylinder3D);
    scene
        .world
        .insert_component(child, Transform::from_xyz(0.0, -1.5, 0.0));
    scene.set_parent(child, parent).expect("valid parent link");
    scene.update_global_transforms();

    let booster_world = scene
        .world
        .world_transform_of(child)
        .expect("propagated global transform");
    assert!((booster_world.translation - Vec3::new(10.0, 0.5, -3.0)).length() < 1e-4);

    // Round-trip through both RON and JSON serialization
    let ron_str = scene.to_ron_string().expect("RON serialize");
    let json_str = scene.to_json_string().expect("JSON serialize");
    let from_ron = Scene::from_ron_str(&ron_str).expect("RON deserialize");
    let from_json = Scene::from_json_str(&json_str).expect("JSON deserialize");
    assert_eq!(from_ron.entity_count(), initial_count + 2);
    assert_eq!(from_json.entity_count(), initial_count + 2);
    assert_eq!(from_ron.to_document(), from_json.to_document());

    // Undo restores the original 16-entity scene, and Redo brings back the 18-entity scene
    let undo_snap = history
        .undo(&scene, Some("Rocket Root".to_owned()))
        .expect("undo snapshot");
    let restored = Scene::from_document(&undo_snap.document).expect("restore undo");
    assert_eq!(restored.entity_count(), initial_count);

    let redo_snap = history
        .redo(&restored, Some("Forge Cube".to_owned()))
        .expect("redo snapshot");
    let reapplied = Scene::from_document(&redo_snap.document).expect("restore redo");
    assert_eq!(reapplied.entity_count(), initial_count + 2);
}

#[test]
fn end_to_end_2d_tilemap_animation_physics_particles_and_batching() {
    // 1. Tilemap2D solid collider generation
    let tilemap = create_default_2d_tilemap();
    let solid_colliders = tilemap.solid_tile_colliders();
    assert!(solid_colliders.len() >= 30);

    // 2. Rapier2D physics simulation: falling dynamic body collides with ground + raycast hits it
    let mut phys = PhysicsWorld2D::new(Vec2::new(0.0, -14.0), 64.0);
    let mut scene = Scene::new("2D Integration", WorkspaceMode::Mode2D);
    let ground = scene.create_empty("Ground");
    phys.add_entity_body(
        ground,
        Vec2::new(0.0, -120.0),
        0.0,
        RigidBody2D::static_body(),
        Collider2D::cuboid(Vec2::new(300.0, 24.0)),
    );
    let player = scene.create_empty("Player");
    phys.add_entity_body(
        player,
        Vec2::new(0.0, 60.0),
        0.0,
        RigidBody2D::dynamic(),
        Collider2D::circle(20.0),
    );

    let mut saw_collision = false;
    for _ in 0..90 {
        phys.step(1.0 / 60.0);
        phys.sync_to_world(&mut scene.world);
        if !phys.collision_events().is_empty() {
            saw_collision = true;
        }
    }
    assert!(saw_collision, "Dynamic 2D body should collide with static ground");
    let ray_hit = phys.raycast(Vec2::new(0.0, 200.0), Vec2::new(0.0, -1.0), 500.0);
    assert!(ray_hit.is_some(), "Downward 2D raycast should hit player/ground");

    // 3. 2D SpriteAnimator + ParticleEmitter2D
    let mut animator = SpriteAnimator::new();
    animator.add_clip(SpriteAnimationClip::new("walk", vec![0, 1, 2, 3], 10.0, true));
    assert_eq!(animator.current_tile_index(), Some(0));
    animator.tick(0.25);
    assert_eq!(animator.current_tile_index(), Some(2));

    let mut emitter = ParticleEmitter2D::new(Vec2::ZERO);
    emitter.emit_burst(12);
    assert_eq!(emitter.active_count(), 12);
    emitter.update(0.05);
    assert!(emitter.active_count() > 0);

    // 4. SpriteBatcher coalescing by (sorting_layer, z_order, texture)
    let tex_a = Handle::<Texture2D>::from_raw(0, 1);
    let tex_b = Handle::<Texture2D>::from_raw(1, 1);
    let mut batcher = SpriteBatcher::new();
    batcher.push(
        Transform::from_xy(0.0, 0.0),
        Sprite::new(tex_a, Vec2::splat(32.0)).with_layer_order(1, 0),
    );
    batcher.push(
        Transform::from_xy(40.0, 0.0),
        Sprite::new(tex_b, Vec2::splat(32.0)).with_layer_order(0, 0),
    );
    batcher.push(
        Transform::from_xy(80.0, 0.0),
        Sprite::new(tex_a, Vec2::splat(32.0)).with_layer_order(1, 0),
    );
    let stats = batcher.build();
    assert_eq!(stats.sprite_count, 3);
    assert_eq!(stats.draw_calls, 2, "Identical textures on same layer coalesce into 1 batch");
}

#[test]
fn end_to_end_3d_glb_asset_cache_skeletal_and_rapier3d() {
    let temp_dir = std::env::temp_dir().join("rustforge_m16_3d_integration");
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).expect("create temp dir");

    // 1. Write sample GLB and verify AssetManager deduplicated CPU cache hits/misses
    let glb_path = temp_dir.join("test_pyramid.glb");
    std::fs::write(&glb_path, ModelData::build_sample_pyramid_glb()).expect("write glb");

    let mut assets = AssetManager::new();
    let m1 = assets.load_model(&glb_path).expect("first glb load");
    let m2 = assets.load_model(&glb_path).expect("second cached glb load");
    assert_eq!(assets.stats().cache_misses, 1);
    assert_eq!(assets.stats().cache_hits, 1);
    assert_eq!(m1.meshes.len(), m2.meshes.len());

    let mesh_data = MeshData::from_imported_mesh(&m1.meshes[0]);
    assert!(mesh_data.vertices.len() >= 12);
    assert!(mesh_data.indices.len() >= 18);

    // Also test PNG save + cached texture load
    let tex_path = temp_dir.join("panel.png");
    ImageData::checkerboard(32, 32, 8, [255, 255, 255, 255], [40, 40, 40, 255])
        .save_png(&tex_path)
        .expect("save png");
    let _t1 = assets.load_texture(&tex_path).expect("load tex 1");
    let _t2 = assets.load_texture(&tex_path).expect("load tex 2");
    assert_eq!(assets.stats().cache_hits, 2);

    // 2. 3D Skeleton + SkeletalAnimator keyframe sampling
    let mut skeleton = Skeleton::new();
    let root = skeleton.add_joint("Root", None, Transform::IDENTITY);
    let _tip = skeleton.add_joint("Tip", Some(root), Transform::from_xyz(0.0, 1.0, 0.0));
    let mut clip = AnimationClip3D::new("Rise", 2.0, true);
    clip.channels.push(TransformChannel {
        joint_index: root,
        translations: vec![
            Keyframe::new(0.0, Vec3::ZERO),
            Keyframe::new(2.0, Vec3::new(0.0, 2.0, 0.0)),
        ],
        rotations: Vec::new(),
        scales: Vec::new(),
    });
    let mut skel_anim = SkeletalAnimator::new();
    skel_anim.add_clip(clip);
    skel_anim.tick(1.0);
    let poses = skel_anim.sample_local_poses(&skeleton);
    assert!((poses[root].translation.y - 1.0).abs() < 1e-4);

    // 3. Rapier3D physics gravity + raycast
    let mut phys3d = PhysicsWorld3D::default();
    let mut scene = Scene::new("3D Physics", WorkspaceMode::Mode3D);
    let floor = scene.create_empty("Floor");
    phys3d.add_entity_body(
        floor,
        Vec3::new(0.0, -0.5, 0.0),
        Quat::IDENTITY,
        RigidBody3D::static_body(),
        Collider3D::cuboid(Vec3::new(5.0, 0.5, 5.0)),
    );
    let sphere = scene.create_empty("Ball");
    phys3d.add_entity_body(
        sphere,
        Vec3::new(0.0, 3.0, 0.0),
        Quat::IDENTITY,
        RigidBody3D::dynamic(),
        Collider3D::sphere(0.5),
    );
    for _ in 0..60 {
        phys3d.step(1.0 / 60.0);
        phys3d.sync_to_world(&mut scene.world);
    }
    let ball_y = scene
        .world
        .get_component::<Transform>(sphere)
        .expect("synced transform")
        .translation
        .y;
    assert!(ball_y < 2.5, "3D dynamic sphere should fall under gravity (y={ball_y})");
    assert!(phys3d.raycast(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 20.0).is_some());

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn end_to_end_runtime_project_audio_profiler_and_export() {
    let temp_root = std::env::temp_dir().join("rustforge_m16_full_pipeline");
    let _ = std::fs::remove_dir_all(&temp_root);
    let projects_root = temp_root.join("projects");
    let audio_dir = temp_root.join("audio");

    // 1. AudioEngine headless synthesis & WAV decoding through Kira
    ensure_default_sfx_files(&audio_dir).expect("generate default wav files");
    let mut audio = AudioEngine::new_headless();
    audio
        .play_file(audio_dir.join("chime.wav"), 0.7, false)
        .expect("decode and queue wav clip");
    assert_eq!(audio.loaded_clip_count(), 1);

    // 2. Project creation, multi-scene authoring, and manifest persistence
    let starter = create_default_editor_scene(WorkspaceMode::Mode3D);
    let mut project = ProjectManager::create_project(
        &projects_root,
        "Integration Game",
        "RustForge QA",
        WorkspaceMode::Mode3D,
        Some(&starter),
    )
    .expect("create project");
    let level2_rel = project
        .create_scene("Level 2", WorkspaceMode::Mode2D, None)
        .expect("create second scene");
    assert!(project.resolve_scene_path(&level2_rel).exists());

    // 3. Isolated GameRuntime Play -> Pause -> Resume -> Mutate -> Stop preserves editor scene
    let tilemap = create_default_2d_tilemap();
    let mut editor_scene = create_default_editor_scene(WorkspaceMode::Mode3D);
    let original_doc = editor_scene.to_document();

    let mut input = InputState::new();
    input.on_key_pressed(KeyCode::D);
    let move_x = input.key_axis(KeyCode::A, KeyCode::D);

    let mut runtime = GameRuntime::new();
    runtime
        .play(&editor_scene, Some("Forge Cube".to_owned()), &tilemap)
        .expect("start runtime");
    assert_eq!(runtime.state(), RuntimeState::Running);

    let step1 = runtime.step(
        0.05,
        RuntimeInput {
            move_x,
            move_y: 0.0,
            jump_just_pressed: false,
        },
        WorkspaceMode::Mode3D,
    );
    assert!(step1.fixed_steps >= 2);
    assert!(runtime.pause());
    assert_eq!(runtime.state(), RuntimeState::Paused);
    assert!(runtime.resume());

    // Mutate runtime scene aggressively to verify isolation
    if let Some(rt_scene) = runtime.scene_mut() {
        let _extra = rt_scene.create_object("Runtime Ephemeral", GameObjectKind::Cube3D);
        assert_eq!(rt_scene.entity_count(), editor_scene.entity_count() + 1);
    }

    let stopped = runtime.stop().expect("stop runtime");
    assert_eq!(stopped.1.as_deref(), Some("Forge Cube"));
    assert_eq!(runtime.state(), RuntimeState::Stopped);
    editor_scene.update_global_transforms();
    assert_eq!(
        editor_scene.to_document(),
        original_doc,
        "Editor scene must remain 100% untouched after Play Mode stops"
    );

    // 4. FrameProfiler rolling window metrics
    let mut profiler = FrameProfiler::new(30);
    for i in 0..30 {
        profiler.push(FrameSample {
            total_ms: 8.0 + (i % 4) as f32,
            update_ms: 1.5,
            ui_ms: 2.0,
            render_ms: 4.5,
        });
    }
    let summary = profiler.summary();
    assert_eq!(summary.sample_count, 30);
    assert!(summary.avg_fps > 90.0);
    assert!(summary.one_percent_low_fps > 80.0);

    // 5. Standalone ExportPipeline packaging with synthetic prebuilt executable
    let fake_player = temp_root.join("fake_player.exe");
    std::fs::write(&fake_player, b"RUSTFORGE_TEST_EXE").expect("write dummy exe");
    let export_opts = ExportOptions {
        workspace_root: PathBuf::from("."),
        shared_assets_dir: audio_dir.clone(),
        prebuilt_player_binary: Some(fake_player),
    };
    let report = ExportPipeline::export_project(&project, &export_opts);
    assert!(report.success, "Export failed: {:?}", report.error);
    assert!(report.executable_path.exists());
    assert!(report.output_dir.join("rustforge.ron").exists());
    assert!(report.output_dir.join("scenes").join("main.ron").exists());
    assert!(report.files_packaged >= 4);

    // Ensure every entity in the original scene still has its Name intact
    assert!(
        editor_scene
            .world
            .query::<Name>()
            .iter()
            .any(|(_, n)| n.as_str() == "GLB Golden Pyramid")
    );

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[test]
fn end_to_end_project_templates_forgescript_runtime_and_script_export() {
    let temp_root = std::env::temp_dir().join("rustforge_v1_1_templates_script");
    let _ = std::fs::remove_dir_all(&temp_root);
    let projects_root = temp_root.join("projects");

    // 1. Create a 2D Top-Down RPG project from template (comes with Hero + topdown_hero.rf)
    let project = ProjectManager::create_project_from_template(
        &projects_root,
        "Pixel Quest RPG",
        "Vann Studio",
        ProjectTemplate::TopDownRPG2D,
    )
    .expect("create template project");
    let scripts = project.list_script_files();
    assert!(scripts.iter().any(|s| s == "scripts/topdown_hero.rf"));

    // 2. Load startup scene and run it inside isolated GameRuntime with keyboard input `D`
    let scene = project
        .load_scene(&project.manifest.settings.startup_scene)
        .expect("load template startup scene");
    let tilemap = create_default_2d_tilemap();

    let mut runtime = GameRuntime::new();
    runtime
        .play(&scene, None, &tilemap)
        .expect("start runtime");
    let load_errs = runtime.load_project_scripts(&project.root_dir);
    assert!(load_errs.is_empty(), "Unexpected script errors: {load_errs:?}");
    assert_eq!(runtime.active_script_count(), 2);

    let mut input = InputState::new();
    input.on_key_pressed(KeyCode::D);
    let _ = runtime.step(0.1, RuntimeInput::default(), WorkspaceMode::Mode2D);
    let _ = runtime.step_scripts(0.1, &input);

    // Verify Hero actually moved along +X driven by `scripts/topdown_hero.rf`!
    let rt_scene = runtime.scene().expect("active runtime scene");
    let hero_x = rt_scene
        .world
        .query::<Name>()
        .into_iter()
        .find(|(_, n)| n.as_str() == "Hero")
        .and_then(|(e, _)| rt_scene.world.get_component::<Transform>(e))
        .expect("Hero transform")
        .translation
        .x;
    assert!(hero_x > 10.0, "Hero should move right via ForgeScript (hero_x={hero_x})");

    // 3. Export bundle and verify `scripts/topdown_hero.rf` is packaged alongside scenes & exe
    let fake_exe = temp_root.join("dummy_player.exe");
    std::fs::write(&fake_exe, b"RUSTFORGE_TEST").expect("write dummy exe");
    let opts = ExportOptions {
        workspace_root: PathBuf::from("."),
        shared_assets_dir: temp_root.join("no_shared"),
        prebuilt_player_binary: Some(fake_exe),
    };
    let report = ExportPipeline::export_project(&project, &opts);
    assert!(report.success, "Template export failed: {:?}", report.error);
    assert!(report.output_dir.join("scripts").join("topdown_hero.rf").exists());

    let _ = std::fs::remove_dir_all(&temp_root);
}

#[test]
fn fase1_title_bar_contrast_and_multi_dpi_layout_verification() {
    use rustforge_core::EngineInfo;
    use rustforge_editor::app::format_editor_window_title;
    use rustforge_editor::ui::{
        EditorUiState, ViewportStats, apply_rustforge_theme, draw_editor_ui, theme,
    };
    use rustforge_project::{Project, ProjectManifest};
    use rustforge_renderer_2d::Camera2D;
    use rustforge_renderer_3d::Camera3D;

    // 1. Verify window title bar updates across Hub, Script, 2D, and 3D and consistently says `v1.1.0 Alpha`
    let script_title = format_editor_window_title(
        "RustForge Engine",
        WorkspaceMode::Mode3D,
        false,
        true,
        Some("scripts/rotator_3d.rf"),
        true,
        true,
        false,
        false,
        true,
    );
    assert!(script_title.contains("v1.1.0 Alpha"));
    assert!(script_title.contains("Script Editor"));
    assert!(script_title.contains("scripts/rotator_3d.rf*"));
    assert!(
        !script_title.contains("3D Workspace"),
        "Title bar must NOT show '3D Workspace' while in Script mode: {script_title}"
    );

    let hub_title = format_editor_window_title(
        "RustForge Engine",
        WorkspaceMode::Mode3D,
        true,
        false,
        None,
        false,
        true,
        false,
        false,
        true,
    );
    assert!(hub_title.contains("v1.1.0 Alpha"));
    assert!(hub_title.contains("Project Hub"));

    let title_3d = format_editor_window_title(
        "RustForge Engine",
        WorkspaceMode::Mode3D,
        false,
        false,
        None,
        false,
        true,
        false,
        false,
        true,
    );
    assert!(title_3d.contains("v1.1.0 Alpha"));
    assert!(title_3d.contains("3D Workspace"));

    // 2. Verify selection contrast (white text over accent blue — never blue-on-blue)
    let ctx = egui::Context::default();
    apply_rustforge_theme(&ctx);
    let sel = ctx.style().visuals.selection;
    assert_eq!(sel.bg_fill, theme::ACCENT_BLUE);
    assert_eq!(sel.stroke.color, egui::Color32::WHITE);

    // 3. Run full editor UI layout across 1280x720 and 1920x1080 at 100%, 125%, and 150% DPI
    let mut scene = create_default_editor_scene(WorkspaceMode::Mode3D);
    let mut project = Project {
        root_dir: PathBuf::from("projects/default_project"),
        manifest: ProjectManifest::new("Default Project", "Dev", WorkspaceMode::Mode3D),
    };
    let mut asset_manager = AssetManager::new();
    let history = UndoHistory::default();
    let profiler = FrameProfiler::default();
    let camera_2d = Camera2D::new(960.0, 540.0);
    let camera_3d = Camera3D::default();
    let stats = ViewportStats {
        fps: 120.0,
        frame_ms: 8.33,
        workspace: WorkspaceMode::Mode3D,
        adapter_name: "NVIDIA GeForce RTX 3050 6GB Laptop GPU".to_owned(),
        entity_count: scene.entity_count(),
        sprites_2d: 0,
        draw_calls_2d: 0,
        tilemap_tiles: 40,
        physics_2d_bodies: 38,
        meshes_3d: 9,
        triangles_3d: 4994,
        physics_3d_bodies: 4,
        lighting_2d_enabled: true,
        pixel_perfect_2d: false,
        ortho_3d: false,
        skybox_3d_enabled: true,
        shadows_3d_enabled: true,
        audio_available: true,
        audio_muted: false,
        audio_volume: 0.8,
        project_name: "Default Project".to_owned(),
        active_scene_rel: "scenes/main.ron".to_owned(),
        gpu_3d_meshes: 6,
        gpu_3d_materials: 9,
        gpu_3d_textures: 2,
        gpu_2d_textures_cached: 0,
        audio_clips_cached: 0,
    };

    let mut ui_state = EditorUiState::default();
    ui_state.asset_dir = PathBuf::from("assets/audio");
    ui_state.selected_asset = Some(PathBuf::from("assets/audio/jump.wav"));

    let test_configs: [(f32, f32, f32); 6] = [
        (1280.0, 720.0, 1.0),
        (1280.0, 720.0, 1.25),
        (1280.0, 720.0, 1.5),
        (1920.0, 1080.0, 1.0),
        (1920.0, 1080.0, 1.25),
        (1920.0, 1080.0, 1.5),
    ];

    for (phys_w, phys_h, scale) in test_configs {
        let logical_w = phys_w / scale;
        let logical_h = phys_h / scale;
        let screen_rect = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(logical_w, logical_h),
        );
        let raw_input = egui::RawInput {
            screen_rect: Some(screen_rect),
            ..Default::default()
        };

        // Run 2 frames so egui panel sizes converge cleanly
        let mut last_output = None;
        for _ in 0..2 {
            let out = ctx.run(raw_input.clone(), |ctx| {
                draw_editor_ui(
                    ctx,
                    &mut ui_state,
                    &mut scene,
                    &mut project,
                    &mut asset_manager,
                    &history,
                    &profiler,
                    &camera_2d,
                    &camera_3d,
                    egui::TextureId::Managed(0),
                    &stats,
                    EngineInfo::current(),
                );
            });
            last_output = Some(out);
        }

        // Recursively inspect all painted text shapes (including inside Shape::Vec)
        let out = last_output.expect("egui output");
        let mut path_rect: Option<(egui::Rect, egui::Rect)> = None;
        let mut models_rect: Option<(egui::Rect, egui::Rect)> = None;
        let mut disk_rect: Option<(egui::Rect, egui::Rect)> = None;

        fn visit_shape(
            shape: &egui::Shape,
            clip: egui::Rect,
            path_rect: &mut Option<(egui::Rect, egui::Rect)>,
            models_rect: &mut Option<(egui::Rect, egui::Rect)>,
            disk_rect: &mut Option<(egui::Rect, egui::Rect)>,
        ) {
            match shape {
                egui::Shape::Text(text_shape) => {
                    let text = text_shape.galley.text();
                    let rect = text_shape.visual_bounding_rect();
                    if text == "audio" || text == "assets/audio" {
                        *path_rect = Some((rect, clip));
                    } else if text == "Models" {
                        *models_rect = Some((rect, clip));
                    } else if text == "DISK" || text == "CACHED" {
                        *disk_rect = Some((rect, clip));
                    }
                }
                egui::Shape::Vec(inner) => {
                    for s in inner {
                        visit_shape(s, clip, path_rect, models_rect, disk_rect);
                    }
                }
                _ => {}
            }
        }

        for clipped in &out.shapes {
            visit_shape(
                &clipped.shape,
                clipped.clip_rect,
                &mut path_rect,
                &mut models_rect,
                &mut disk_rect,
            );
        }

        let (pr, _) = path_rect.expect("assets/audio path label must render");
        let (mr, _) = models_rect.expect("Models filter label must render");
        assert!(
            !pr.intersects(mr),
            "Overlap at {phys_w}x{phys_h} @ {scale}x: path {pr:?} intersects Models {mr:?}"
        );
        if let Some((dr, dclip)) = disk_rect {
            assert!(
                dr.max.x <= dclip.max.x + 1.0 && dr.max.x <= screen_rect.max.x + 0.5,
                "Asset Preview badge clipped at {phys_w}x{phys_h} @ {scale}x: rect {dr:?}, clip {dclip:?}, screen {screen_rect:?}"
            );
        }
    }
}

#[test]
fn fase3_fullscreen_script_editor_diagnostics_autocomplete_and_ctrl_p_guard() {
    use rustforge_core::EngineInfo;
    use rustforge_editor::ui::{EditorAction, EditorUiState, apply_rustforge_theme, draw_editor_ui};
    use rustforge_renderer_2d::Camera2D;
    use rustforge_renderer_3d::Camera3D;

    let temp_root = std::env::temp_dir().join("rustforge_fase3_script_editor_test");
    let _ = std::fs::remove_dir_all(&temp_root);
    let mut project = ProjectManager::create_project_from_template(
        &temp_root,
        "Fase3 Script QA",
        "RustForge QA",
        ProjectTemplate::Sandbox3D,
    )
    .expect("create sandbox project");
    let mut scene = create_default_editor_scene(WorkspaceMode::Mode3D);
    let mut asset_manager = AssetManager::new();
    let history = rustforge_editor::history::UndoHistory::default();
    let profiler = FrameProfiler::new(60);
    let camera_2d = Camera2D::new(1280.0, 720.0);
    let camera_3d = Camera3D::default();
    let stats = rustforge_editor::ui::ViewportStats {
        fps: 120.0,
        frame_ms: 8.33,
        workspace: WorkspaceMode::Mode3D,
        adapter_name: "Test GPU".to_owned(),
        entity_count: scene.entity_count(),
        sprites_2d: 0,
        draw_calls_2d: 0,
        tilemap_tiles: 0,
        physics_2d_bodies: 0,
        meshes_3d: 4,
        triangles_3d: 200,
        physics_3d_bodies: 2,
        lighting_2d_enabled: true,
        pixel_perfect_2d: false,
        ortho_3d: false,
        skybox_3d_enabled: true,
        shadows_3d_enabled: true,
        audio_available: false,
        audio_muted: false,
        audio_volume: 0.8,
        project_name: project.manifest.name.clone(),
        active_scene_rel: "scenes/main.ron".to_owned(),
        gpu_3d_meshes: 4,
        gpu_3d_materials: 4,
        gpu_3d_textures: 1,
        gpu_2d_textures_cached: 0,
        audio_clips_cached: 0,
    };

    for (phys_w, phys_h, scale) in [
        (1280.0_f32, 720.0_f32, 1.0_f32),
        (1280.0_f32, 720.0_f32, 1.5_f32),
        (1920.0_f32, 1080.0_f32, 1.25_f32),
    ] {
        let ctx = egui::Context::default();
        apply_rustforge_theme(&ctx);
        let mut ui_state = EditorUiState::default();
        ui_state.script_editor_active = true;
        ui_state.script_workspace.open_or_focus_tab(
            "scripts/broken_test.rf",
            "export var speed = 5.0\nfn on_update(dt) {\n    self.bad_prop = 1.0\n}\n".to_owned(),
        );
        ui_state.script_workspace.open_or_focus_tab(
            "scripts/rotator_3d.rf",
            "export var speed = 2.0\nfn on_update(dt) {\n    rotate_y(speed * dt)\n}\n".to_owned(),
        );
        ui_state.script_workspace.active_tab = 0;

        let screen_rect =
            egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(phys_w / scale, phys_h / scale));

        // Frame 1 & 2: render fullscreen script workspace + verify Ctrl+P opens Quick Open (NOT Play!)
        let mut raw = egui::RawInput {
            screen_rect: Some(screen_rect),
            ..Default::default()
        };
        raw.viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(scale);
        raw.events.push(egui::Event::Key {
            key: egui::Key::P,
            physical_key: Some(egui::Key::P),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::CTRL,
        });

        let out = ctx.run(raw, |ctx| {
            draw_editor_ui(
                ctx,
                &mut ui_state,
                &mut scene,
                &mut project,
                &mut asset_manager,
                &history,
                &profiler,
                &camera_2d,
                &camera_3d,
                egui::TextureId::Managed(0),
                &stats,
                EngineInfo::current(),
            );
        });

        assert!(
            ui_state.script_workspace.quick_open_visible,
            "Ctrl+P in Script workspace must open Quick Open palette"
        );
        let actions = ui_state.drain_actions();
        assert!(
            !actions
                .iter()
                .any(|a| matches!(a, EditorAction::PlaySimulation)),
            "Ctrl+P in Script workspace must NEVER trigger PlaySimulation"
        );
        assert_eq!(
            ui_state.script_workspace.status_errors, 1,
            "Real ForgeScript parser/semantic analyzer must detect `self.bad_prop` error"
        );
        assert_eq!(ui_state.script_workspace.tabs.len(), 2);

        // Verify Hierarchy and Inspector are NOT painted in fullscreen Script mode
        let mut saw_inspector_or_hierarchy_tab = false;
        fn check_hidden_panels(shape: &egui::Shape, found: &mut bool) {
            match shape {
                egui::Shape::Text(t) => {
                    let s = t.galley.text();
                    if s == "Filter entities..." || s == "+ Add Component" {
                        *found = true;
                    }
                }
                egui::Shape::Vec(v) => {
                    for inner in v {
                        check_hidden_panels(inner, found);
                    }
                }
                _ => {}
            }
        }
        for clipped in &out.shapes {
            check_hidden_panels(&clipped.shape, &mut saw_inspector_or_hierarchy_tab);
        }
        assert!(
            !saw_inspector_or_hierarchy_tab,
            "Hierarchy & Inspector must be hidden in fullscreen Script workspace"
        );
    }

    let _ = std::fs::remove_dir_all(&temp_root);
}
