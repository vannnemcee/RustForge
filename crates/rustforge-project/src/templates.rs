//! Unity/Godot-style starter project templates with pre-wired scenes and ForgeScript (`.rf`) behaviors.

use rustforge_core::{Color, Rect, Transform, Vec2, Vec3, WorkspaceMode};
use rustforge_scene::{
    GameObjectKind, MeshComponent3D, Primitive3D, Scene, ScriptComponent, SpriteComponent2D, Tag,
};
use rustforge_script::{ScriptPreset, script_preset_source};

const DEFAULT_SPRITE_SHEET: &str = "assets/sprites/default_sheet.png";
const BACKDROP_TOKEN: &str = "builtin://checkerboard_2d";
const DEFAULT_GLB_MODEL: &str = "assets/models/pyramid.glb";

/// Built-in starter project templates presented in the Unity/Godot-style Project Hub.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectTemplate {
    /// Clean 2D scene with a camera and controllable starter sprite + script.
    Empty2D,
    /// Clean 3D scene with camera, sun light, ground plane, and scripted starter cube.
    Empty3D,
    /// 2D Platformer starter with player controller script, collectibles, and 2D lighting.
    Platformer2D,
    /// 2D Top-Down Adventure / RPG starter with 4-way hero movement script and shrine.
    TopDownRPG2D,
    /// Rich 3D Sandbox with PBR primitives, GLB model, Rapier3D physics ball, and WASD cube script.
    Sandbox3D,
    /// Endless 2D Flappy Bird with flap physics, infinite wrapping pipes, and score coins.
    FlappyBird2D,
    /// Simple 3D First-Person Shooter Arena with WASD+aim rig, firing bolt, targets, and PCF shadows.
    FpsArena3D,
}

impl ProjectTemplate {
    /// All templates in Project Hub display order.
    pub const ALL: [Self; 7] = [
        Self::Platformer2D,
        Self::TopDownRPG2D,
        Self::Sandbox3D,
        Self::Empty2D,
        Self::Empty3D,
        Self::FlappyBird2D,
        Self::FpsArena3D,
    ];

    /// Display title on template cards.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Empty2D => "Empty 2D Project",
            Self::Empty3D => "Empty 3D Project",
            Self::Platformer2D => "2D Platformer",
            Self::TopDownRPG2D => "2D Top-Down RPG",
            Self::Sandbox3D => "3D PBR Sandbox",
            Self::FlappyBird2D => "Flappy Bird Endless",
            Self::FpsArena3D => "3D FPS Arena",
        }
    }

    /// Short 1-line description on template cards.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Empty2D => "Minimal 2D workspace with camera, sprite, and starter movement script.",
            Self::Empty3D => "Minimal 3D workspace with directional light, floor, and rotating cube.",
            Self::Platformer2D => "Side-scrolling 2D platformer with Rapier2D jump script & collectibles.",
            Self::TopDownRPG2D => "4-directional WASD top-down adventure with Hero script & glowing crystal.",
            Self::Sandbox3D => "Full 3D PBR scene with WASD mover script, GLB model, and Rapier3D physics.",
            Self::FlappyBird2D => "Endless 2D Flappy Bird with Space flap, infinite wrapping pipes, & score.",
            Self::FpsArena3D => "Simple 3D FPS arena with first-person WASD+aim, blaster bolt, targets, & shadows.",
        }
    }

    /// Short dimension badge (`"2D"` or `"3D"`).
    #[must_use]
    pub const fn badge(self) -> &'static str {
        match self.workspace_mode() {
            WorkspaceMode::Mode2D => "2D",
            WorkspaceMode::Mode3D => "3D",
        }
    }

    /// Default [`WorkspaceMode`] associated with this template.
    #[must_use]
    pub const fn workspace_mode(self) -> WorkspaceMode {
        match self {
            Self::Empty2D | Self::Platformer2D | Self::TopDownRPG2D | Self::FlappyBird2D => {
                WorkspaceMode::Mode2D
            }
            Self::Empty3D | Self::Sandbox3D | Self::FpsArena3D => WorkspaceMode::Mode3D,
        }
    }

    /// Generates the starter [`Scene`] and list of `(relative_script_path, source_code)` files.
    #[must_use]
    pub fn build_starter_content(self) -> (Scene, Vec<(String, String)>) {
        match self {
            Self::Empty2D => {
                let mut scene = Scene::new("Main 2D Scene", WorkspaceMode::Mode2D);
                let _cam = scene.create_object("Main 2D Camera", GameObjectKind::Camera2D);
                let player = scene.create_object("Player", GameObjectKind::Sprite2D);
                scene.world.insert_component(
                    player,
                    SpriteComponent2D {
                        texture_asset: Some(DEFAULT_SPRITE_SHEET.to_owned()),
                        size: Vec2::splat(64.0),
                        uv_rect: Rect::new(0.0, 0.5, 0.5, 0.5),
                        sorting_layer: 2,
                        z_order: 1,
                        ..SpriteComponent2D::default()
                    },
                );
                scene
                    .world
                    .insert_component(player, ScriptComponent::new("scripts/player_2d.rf"));
                scene.update_global_transforms();
                (
                    scene,
                    vec![(
                        "scripts/player_2d.rf".to_owned(),
                        script_preset_source(ScriptPreset::TopDown2D).to_owned(),
                    )],
                )
            }
            Self::Empty3D => {
                let mut scene = Scene::new("Main 3D Scene", WorkspaceMode::Mode3D);
                let _cam = scene.create_object("Main Camera", GameObjectKind::Camera3D);
                let _sun = scene.create_object("Sun Light", GameObjectKind::DirectionalLight3D);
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
                let cube = scene.create_object("Starter Cube", GameObjectKind::Cube3D);
                scene
                    .world
                    .insert_component(cube, Transform::from_xyz(0.0, 1.0, 0.0));
                scene.world.insert_component(
                    cube,
                    MeshComponent3D::primitive(Primitive3D::Cube, Color::rgb(0.92, 0.45, 0.18)),
                );
                scene
                    .world
                    .insert_component(cube, ScriptComponent::new("scripts/rotator_3d.rf"));
                scene.update_global_transforms();
                (
                    scene,
                    vec![(
                        "scripts/rotator_3d.rf".to_owned(),
                        script_preset_source(ScriptPreset::Oscillator).to_owned(),
                    )],
                )
            }
            Self::Platformer2D => {
                let mut scene = Scene::new("Platformer Level 1", WorkspaceMode::Mode2D);
                let _cam = scene.create_object("Main 2D Camera", GameObjectKind::Camera2D);
                let _light = scene.create_object("Ambient Torch", GameObjectKind::Light2D);

                let backdrop = scene.create_object("Level Backdrop", GameObjectKind::Sprite2D);
                scene.world.insert_component(
                    backdrop,
                    SpriteComponent2D {
                        texture_asset: Some(BACKDROP_TOKEN.to_owned()),
                        size: Vec2::new(768.0, 480.0),
                        color: Color::rgba(1.0, 1.0, 1.0, 0.88),
                        sorting_layer: -1,
                        z_order: 0,
                        ..SpriteComponent2D::default()
                    },
                );

                let player = scene.create_object("Physics Slime", GameObjectKind::Sprite2D);
                scene
                    .world
                    .insert_component(player, Tag::new("PhysicsSlime2D"));
                scene
                    .world
                    .insert_component(player, Transform::from_xy(-80.0, 120.0));
                scene.world.insert_component(
                    player,
                    SpriteComponent2D {
                        texture_asset: Some(DEFAULT_SPRITE_SHEET.to_owned()),
                        size: Vec2::splat(64.0),
                        uv_rect: Rect::new(0.0, 0.5, 0.5, 0.5),
                        sorting_layer: 2,
                        z_order: 2,
                        ..SpriteComponent2D::default()
                    },
                );
                scene.world.insert_component(
                    player,
                    ScriptComponent::new("scripts/platformer_player.rf"),
                );

                let coin = scene.create_object("Collectible Coin", GameObjectKind::Sprite2D);
                scene
                    .world
                    .insert_component(coin, Transform::from_xy(160.0, 64.0));
                scene.world.insert_component(
                    coin,
                    SpriteComponent2D {
                        texture_asset: Some(DEFAULT_SPRITE_SHEET.to_owned()),
                        size: Vec2::splat(56.0),
                        uv_rect: Rect::new(0.5, 0.0, 0.5, 0.5),
                        sorting_layer: 2,
                        z_order: 1,
                        ..SpriteComponent2D::default()
                    },
                );
                scene
                    .world
                    .insert_component(coin, ScriptComponent::new("scripts/coin_bob.rf"));

                scene.update_global_transforms();
                (
                    scene,
                    vec![
                        (
                            "scripts/platformer_player.rf".to_owned(),
                            script_preset_source(ScriptPreset::Platformer2D).to_owned(),
                        ),
                        (
                            "scripts/coin_bob.rf".to_owned(),
                            script_preset_source(ScriptPreset::Oscillator).to_owned(),
                        ),
                    ],
                )
            }
            Self::TopDownRPG2D => {
                let mut scene = Scene::new("Overworld Village", WorkspaceMode::Mode2D);
                let _cam = scene.create_object("Main 2D Camera", GameObjectKind::Camera2D);
                let _light = scene.create_object("Shrine Glow", GameObjectKind::Light2D);

                let ground = scene.create_object("Grass Arena", GameObjectKind::Sprite2D);
                scene.world.insert_component(
                    ground,
                    SpriteComponent2D {
                        texture_asset: Some(BACKDROP_TOKEN.to_owned()),
                        size: Vec2::new(820.0, 520.0),
                        color: Color::rgba(0.65, 0.88, 0.72, 0.95),
                        sorting_layer: -1,
                        z_order: 0,
                        ..SpriteComponent2D::default()
                    },
                );

                let hero = scene.create_object("Hero", GameObjectKind::Sprite2D);
                scene
                    .world
                    .insert_component(hero, Transform::from_xy(0.0, 0.0));
                scene.world.insert_component(
                    hero,
                    SpriteComponent2D {
                        texture_asset: Some(DEFAULT_SPRITE_SHEET.to_owned()),
                        size: Vec2::splat(64.0),
                        uv_rect: Rect::new(0.0, 0.5, 0.5, 0.5),
                        sorting_layer: 2,
                        z_order: 2,
                        ..SpriteComponent2D::default()
                    },
                );
                scene
                    .world
                    .insert_component(hero, ScriptComponent::new("scripts/topdown_hero.rf"));

                let crystal = scene.create_object("Ancient Crystal", GameObjectKind::Sprite2D);
                scene
                    .world
                    .insert_component(crystal, Transform::from_xy(190.0, 90.0));
                scene.world.insert_component(
                    crystal,
                    SpriteComponent2D {
                        texture_asset: Some(DEFAULT_SPRITE_SHEET.to_owned()),
                        size: Vec2::splat(64.0),
                        uv_rect: Rect::new(0.0, 0.0, 0.5, 0.5),
                        sorting_layer: 2,
                        z_order: 1,
                        ..SpriteComponent2D::default()
                    },
                );
                scene
                    .world
                    .insert_component(crystal, ScriptComponent::new("scripts/crystal_float.rf"));

                scene.update_global_transforms();
                (
                    scene,
                    vec![
                        (
                            "scripts/topdown_hero.rf".to_owned(),
                            script_preset_source(ScriptPreset::TopDown2D).to_owned(),
                        ),
                        (
                            "scripts/crystal_float.rf".to_owned(),
                            script_preset_source(ScriptPreset::Oscillator).to_owned(),
                        ),
                    ],
                )
            }
            Self::Sandbox3D => {
                let mut scene = Scene::new("3D PBR Sandbox", WorkspaceMode::Mode3D);
                let _cam = scene.create_object("Main Camera", GameObjectKind::Camera3D);
                let _sun = scene.create_object("Key Directional Light", GameObjectKind::DirectionalLight3D);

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

                let hero_cube = scene.create_object("Player Cube", GameObjectKind::Cube3D);
                scene
                    .world
                    .insert_component(hero_cube, Transform::from_xyz(0.0, 0.8, 0.0));
                scene.world.insert_component(
                    hero_cube,
                    MeshComponent3D {
                        primitive: Some(Primitive3D::Cube),
                        model_asset: None,
                        base_color: Color::rgb(0.92, 0.42, 0.16),
                        roughness: 0.32,
                        metallic: 0.25,
                        visible: true,
                    },
                );
                scene
                    .world
                    .insert_component(hero_cube, ScriptComponent::new("scripts/player_3d.rf"));

                let ball = scene.create_object("Physics 3D Sphere", GameObjectKind::Sphere3D);
                scene.world.insert_component(ball, Tag::new("PhysicsBall3D"));
                scene.world.insert_component(
                    ball,
                    Transform::from_xyz(-1.4, 3.6, 1.6).with_scale(Vec3::splat(0.72)),
                );
                scene.world.insert_component(
                    ball,
                    MeshComponent3D {
                        primitive: Some(Primitive3D::Sphere),
                        model_asset: None,
                        base_color: Color::rgb(0.95, 0.24, 0.34),
                        roughness: 0.20,
                        metallic: 0.55,
                        visible: true,
                    },
                );

                let pyramid = scene.create_empty("GLB Golden Pyramid");
                scene
                    .world
                    .insert_component(pyramid, Transform::from_xyz(2.0, 0.0, 1.6));
                scene.world.insert_component(
                    pyramid,
                    MeshComponent3D {
                        primitive: None,
                        model_asset: Some(DEFAULT_GLB_MODEL.to_owned()),
                        base_color: Color::rgb(0.96, 0.78, 0.28),
                        roughness: 0.24,
                        metallic: 0.85,
                        visible: true,
                    },
                );
                scene
                    .world
                    .insert_component(pyramid, ScriptComponent::new("scripts/relic_spin.rf"));

                scene.update_global_transforms();
                (
                    scene,
                    vec![
                        (
                            "scripts/player_3d.rf".to_owned(),
                            script_preset_source(ScriptPreset::Mover3D).to_owned(),
                        ),
                        (
                            "scripts/relic_spin.rf".to_owned(),
                            script_preset_source(ScriptPreset::Oscillator).to_owned(),
                        ),
                    ],
                )
            }
            Self::FlappyBird2D => build_flappy_bird_endless_template(),
            Self::FpsArena3D => build_fps_arena_3d_template(),
        }
    }
}

fn build_flappy_bird_endless_template() -> (Scene, Vec<(String, String)>) {
    let mut scene = Scene::new("Flappy Bird Endless", WorkspaceMode::Mode2D);
    let _cam = scene.create_object("Main 2D Camera", GameObjectKind::Camera2D);
    let _light = scene.create_object("Sky Light", GameObjectKind::Light2D);

    // Sky Backdrop
    let sky = scene.create_object("Sky Backdrop", GameObjectKind::Sprite2D);
    scene.world.insert_component(
        sky,
        SpriteComponent2D {
            texture_asset: Some(BACKDROP_TOKEN.to_owned()),
            size: Vec2::new(980.0, 560.0),
            color: Color::rgba(0.42, 0.74, 0.96, 1.0),
            sorting_layer: -2,
            z_order: 0,
            ..SpriteComponent2D::default()
        },
    );

    // Ground Strip
    let ground = scene.create_object("Ground Strip", GameObjectKind::Sprite2D);
    scene
        .world
        .insert_component(ground, Transform::from_xy(0.0, -238.0));
    scene.world.insert_component(
        ground,
        SpriteComponent2D {
            texture_asset: None,
            size: Vec2::new(980.0, 68.0),
            color: Color::rgb(0.45, 0.72, 0.30),
            sorting_layer: 3,
            z_order: 10,
            ..SpriteComponent2D::default()
        },
    );

    // Player Bird
    let bird = scene.create_object("Flappy Bird", GameObjectKind::Sprite2D);
    scene
        .world
        .insert_component(bird, Transform::from_xy(-140.0, 40.0));
    scene.world.insert_component(
        bird,
        SpriteComponent2D {
            texture_asset: Some(DEFAULT_SPRITE_SHEET.to_owned()),
            size: Vec2::splat(48.0),
            uv_rect: Rect::new(0.5, 0.0, 0.5, 0.5),
            color: Color::rgb(1.0, 0.92, 0.35),
            sorting_layer: 4,
            z_order: 20,
            ..SpriteComponent2D::default()
        },
    );
    scene
        .world
        .insert_component(bird, ScriptComponent::new("scripts/flappy_bird.rf"));

    // 4 Endless Wrapping Pipe Pairs (top + bottom pipes stay paired via matching `phase`)
    let pipe_configs = [
        (1usize, 180.0_f32, 0.4_f32),
        (2usize, 410.0_f32, 1.9_f32),
        (3usize, 640.0_f32, 3.4_f32),
        (4usize, 870.0_f32, 4.9_f32),
    ];
    for (idx, start_x, phase) in pipe_configs {
        // Top Pipe
        let top = scene.create_object(format!("Pipe {idx} Top"), GameObjectKind::Sprite2D);
        scene
            .world
            .insert_component(top, Transform::from_xy(start_x, 215.0));
        scene.world.insert_component(
            top,
            SpriteComponent2D {
                texture_asset: None,
                size: Vec2::new(66.0, 270.0),
                color: Color::rgb(0.18, 0.74, 0.32),
                sorting_layer: 1,
                z_order: idx as i32,
                ..SpriteComponent2D::default()
            },
        );
        let mut top_script = ScriptComponent::new("scripts/flappy_pipe.rf");
        top_script.float_overrides.insert("base_y".to_owned(), 215.0);
        top_script.float_overrides.insert("phase".to_owned(), phase);
        scene.world.insert_component(top, top_script);

        // Bottom Pipe (symmetric gap of ~160 px between top & bottom!)
        let bot = scene.create_object(format!("Pipe {idx} Bottom"), GameObjectKind::Sprite2D);
        scene
            .world
            .insert_component(bot, Transform::from_xy(start_x, -215.0));
        scene.world.insert_component(
            bot,
            SpriteComponent2D {
                texture_asset: None,
                size: Vec2::new(66.0, 270.0),
                color: Color::rgb(0.15, 0.66, 0.28),
                sorting_layer: 1,
                z_order: idx as i32,
                ..SpriteComponent2D::default()
            },
        );
        let mut bot_script = ScriptComponent::new("scripts/flappy_pipe.rf");
        bot_script
            .float_overrides
            .insert("base_y".to_owned(), -215.0);
        bot_script.float_overrides.insert("phase".to_owned(), phase);
        scene.world.insert_component(bot, bot_script);

        // Floating Gold Coin right inside the gap for pairs 1 and 3
        if idx == 1 || idx == 3 {
            let coin = scene.create_object(format!("Score Coin {idx}"), GameObjectKind::Sprite2D);
            scene
                .world
                .insert_component(coin, Transform::from_xy(start_x, 0.0));
            scene.world.insert_component(
                coin,
                SpriteComponent2D {
                    texture_asset: Some(DEFAULT_SPRITE_SHEET.to_owned()),
                    size: Vec2::splat(34.0),
                    uv_rect: Rect::new(0.0, 0.0, 0.5, 0.5),
                    color: Color::rgb(1.0, 0.90, 0.28),
                    sorting_layer: 2,
                    z_order: 5,
                    ..SpriteComponent2D::default()
                },
            );
            let mut coin_script = ScriptComponent::new("scripts/flappy_pipe.rf");
            coin_script.float_overrides.insert("base_y".to_owned(), 0.0);
            coin_script
                .float_overrides
                .insert("phase".to_owned(), phase);
            scene.world.insert_component(coin, coin_script);
        }
    }

    scene.update_global_transforms();
    (
        scene,
        vec![
            (
                "scripts/flappy_bird.rf".to_owned(),
                script_preset_source(ScriptPreset::FlappyBird2D).to_owned(),
            ),
            (
                "scripts/flappy_pipe.rf".to_owned(),
                script_preset_source(ScriptPreset::FlappyPipe2D).to_owned(),
            ),
        ],
    )
}

fn build_fps_arena_3d_template() -> (Scene, Vec<(String, String)>) {
    let mut scene = Scene::new("3D FPS Arena", WorkspaceMode::Mode3D);
    let _cam = scene.create_object("Main Camera", GameObjectKind::Camera3D);
    let _sun = scene.create_object("Sun Light", GameObjectKind::DirectionalLight3D);
    let point = scene.create_object("Arena Accent Light", GameObjectKind::PointLight3D);
    scene
        .world
        .insert_component(point, Transform::from_xyz(0.0, 3.6, -2.0));

    // Arena Ground Floor (receives crisp 2048x2048 PCF shadows)
    let floor = scene.create_object("Arena Floor", GameObjectKind::Plane3D);
    scene.world.insert_component(
        floor,
        MeshComponent3D {
            primitive: Some(Primitive3D::Plane),
            model_asset: None,
            base_color: Color::rgb(0.28, 0.30, 0.35),
            roughness: 0.85,
            metallic: 0.05,
            visible: true,
        },
    );

    // 4 Tactical Cover Pillars casting real-time shadows across the arena
    let pillars = [
        ("Cover Pillar NW", Vec3::new(-3.2, 1.1, -2.4)),
        ("Cover Pillar NE", Vec3::new(3.2, 1.1, -2.4)),
        ("Cover Pillar SW", Vec3::new(-3.2, 0.85, 1.8)),
        ("Cover Pillar SE", Vec3::new(3.2, 0.85, 1.8)),
    ];
    for (name, pos) in pillars {
        let p = scene.create_object(name, GameObjectKind::Cube3D);
        scene.world.insert_component(
            p,
            Transform::from_translation(pos).with_scale(Vec3::new(0.85, 1.65, 0.85)),
        );
        scene.world.insert_component(
            p,
            MeshComponent3D {
                primitive: Some(Primitive3D::Cube),
                model_asset: None,
                base_color: Color::rgb(0.42, 0.46, 0.54),
                roughness: 0.65,
                metallic: 0.15,
                visible: true,
            },
        );
    }

    // Back Range Wall
    let wall = scene.create_object("Range Back Wall", GameObjectKind::Cube3D);
    scene.world.insert_component(
        wall,
        Transform::from_xyz(0.0, 1.4, -5.6).with_scale(Vec3::new(8.2, 2.2, 0.35)),
    );
    scene.world.insert_component(
        wall,
        MeshComponent3D {
            primitive: Some(Primitive3D::Cube),
            model_asset: None,
            base_color: Color::rgb(0.24, 0.27, 0.33),
            roughness: 0.8,
            metallic: 0.1,
            visible: true,
        },
    );

    // First-Person Player Rig (camera locks onto `"FpsPlayer"` automatically during Play Mode!)
    let player = scene.create_empty("FPS Player");
    scene
        .world
        .insert_component(player, Tag::new("FpsPlayer"));
    scene
        .world
        .insert_component(player, Transform::from_xyz(0.0, 1.15, 4.5));
    scene
        .world
        .insert_component(player, ScriptComponent::new("scripts/fps_controller.rf"));

    // 3D Blaster Barrel attached as child of FPS Player so it moves & turns with your view
    let blaster = scene.create_object("Blaster Barrel", GameObjectKind::Cube3D);
    scene.world.insert_component(
        blaster,
        Transform::from_xyz(0.32, -0.24, -0.82).with_scale(Vec3::new(0.11, 0.11, 0.58)),
    );
    scene.world.insert_component(
        blaster,
        MeshComponent3D {
            primitive: Some(Primitive3D::Cube),
            model_asset: None,
            base_color: Color::rgb(0.18, 0.22, 0.28),
            roughness: 0.28,
            metallic: 0.82,
            visible: true,
        },
    );
    let _ = scene.world.set_parent(blaster, player);

    // Firing Plasma Bolt (launches forward on F / Enter)
    let bolt = scene.create_object("Plasma Bolt", GameObjectKind::Sphere3D);
    scene.world.insert_component(
        bolt,
        Transform::from_xyz(0.0, -10.0, 0.0).with_scale(Vec3::splat(0.18)),
    );
    scene.world.insert_component(
        bolt,
        MeshComponent3D {
            primitive: Some(Primitive3D::Sphere),
            model_asset: None,
            base_color: Color::rgb(0.25, 0.85, 1.0),
            roughness: 0.12,
            metallic: 0.35,
            visible: true,
        },
    );
    scene
        .world
        .insert_component(bolt, ScriptComponent::new("scripts/fps_bolt.rf"));

    // 3 Moving 3D Target Drones patrolling the shooting gallery
    let drones = [
        (
            "Target Drone Alpha",
            Vec3::new(0.0, 1.5, -3.8),
            Color::rgb(0.95, 0.28, 0.28),
            2.8_f32,
            1.4_f32,
            0.0_f32,
        ),
        (
            "Target Drone Beta",
            Vec3::new(-1.8, 2.2, -4.6),
            Color::rgb(0.96, 0.64, 0.18),
            2.2_f32,
            1.9_f32,
            2.1_f32,
        ),
        (
            "Target Drone Gamma",
            Vec3::new(1.8, 1.2, -1.6),
            Color::rgb(0.32, 0.78, 0.96),
            1.6_f32,
            1.6_f32,
            4.2_f32,
        ),
    ];
    for (name, pos, color, range, speed, phase) in drones {
        let drone = scene.create_object(name, GameObjectKind::Sphere3D);
        scene.world.insert_component(
            drone,
            Transform::from_translation(pos).with_scale(Vec3::splat(0.58)),
        );
        scene.world.insert_component(
            drone,
            MeshComponent3D {
                primitive: Some(Primitive3D::Sphere),
                model_asset: None,
                base_color: color,
                roughness: 0.22,
                metallic: 0.65,
                visible: true,
            },
        );
        let mut drone_script = ScriptComponent::new("scripts/fps_target.rf");
        drone_script
            .float_overrides
            .insert("center_x".to_owned(), pos.x);
        drone_script
            .float_overrides
            .insert("base_y".to_owned(), pos.y);
        drone_script
            .float_overrides
            .insert("patrol_range".to_owned(), range);
        drone_script
            .float_overrides
            .insert("patrol_speed".to_owned(), speed);
        drone_script
            .float_overrides
            .insert("phase".to_owned(), phase);
        scene.world.insert_component(drone, drone_script);
    }

    scene.update_global_transforms();
    (
        scene,
        vec![
            (
                "scripts/fps_controller.rf".to_owned(),
                script_preset_source(ScriptPreset::FpsController3D).to_owned(),
            ),
            (
                "scripts/fps_target.rf".to_owned(),
                script_preset_source(ScriptPreset::FpsTarget3D).to_owned(),
            ),
            (
                "scripts/fps_bolt.rf".to_owned(),
                script_preset_source(ScriptPreset::FpsBolt3D).to_owned(),
            ),
        ],
    )
}

#[cfg(test)]
mod tests {
    use rustforge_script::analyze_script;

    use super::*;

    #[test]
    fn all_project_templates_produce_valid_scenes_and_error_free_scripts() {
        for tpl in ProjectTemplate::ALL {
            let (scene, scripts) = tpl.build_starter_content();
            assert!(
                scene.entity_count() >= 2,
                "template {:?} should have starter entities",
                tpl
            );
            assert!(
                !scripts.is_empty(),
                "template {:?} should include starter scripts",
                tpl
            );
            for (path, src) in &scripts {
                let analysis = analyze_script(src);
                assert!(
                    !analysis.has_errors(),
                    "template {:?} script '{path}' has errors: {:?}",
                    tpl,
                    analysis.diagnostics
                );
            }
        }
    }
}
