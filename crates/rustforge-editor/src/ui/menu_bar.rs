//! Main Menu Bar (`File`, `Edit`, `Project`, `GameObject`, `Component`, `Window`, `Help`),
//! editor Toolbar (including real Undo/Redo, Move/Rotate/Scale, Play/Pause/Stop, and 2D/3D switcher),
//! and Help/About modal windows.

use std::path::PathBuf;

use egui::{Color32, RichText};
use rustforge_core::{EngineInfo, Vec3, WorkspaceMode};
use rustforge_scene::{GameObjectKind, Scene};

use crate::history::UndoHistory;
use crate::ui::theme;
use crate::ui::{
    BottomTab, EditorAction, EditorTool, EditorUiState, ProjectSettingsTab, SimulationState,
    ViewportStats,
};

/// Draws the top Main Menu Bar and primary editor Toolbar.
pub fn draw_menu_and_toolbar(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    scene: &Scene,
    history: &UndoHistory,
    stats: &ViewportStats,
    info: EngineInfo,
) {
    // --- Main Menu Bar ---
    egui::TopBottomPanel::top("rustforge_menu_bar")
        .exact_height(28.0)
        .show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New Scene...").clicked() {
                        ui_state.show_project_settings_modal = true;
                        ui_state.project_settings_tab = ProjectSettingsTab::Scenes;
                        ui_state.project_status = None;
                        ui.close_menu();
                    }
                    if ui.button("Reset Default Sandbox").clicked() {
                        ui_state.push_action(EditorAction::NewDefaultScene);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Save Scene  (F5)").clicked() {
                        ui_state.push_action(EditorAction::SaveScene);
                        ui.close_menu();
                    }
                    if ui.button("Reload Scene  (F9)").clicked() {
                        ui_state.push_action(EditorAction::OpenProjectScene(
                            stats.active_scene_rel.clone(),
                        ));
                        ui.close_menu();
                    }
                    if ui.button("Save Project").clicked() {
                        ui_state.push_action(EditorAction::SaveProject);
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Import Asset...").clicked() {
                        ui_state.show_import_modal = true;
                        ui_state.import_status = None;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Exit  (Esc)").clicked() {
                        ui_state.push_action(EditorAction::ExitApp);
                        ui.close_menu();
                    }
                });

                ui.menu_button("Edit", |ui| {
                    let undo_label = history
                        .next_undo_label()
                        .map_or_else(|| "Undo  (Ctrl+Z)".to_owned(), |l| format!("Undo: {l}  (Ctrl+Z)"));
                    if ui
                        .add_enabled(history.can_undo(), egui::Button::new(undo_label))
                        .clicked()
                    {
                        ui_state.push_action(EditorAction::Undo);
                        ui.close_menu();
                    }

                    let redo_label = history
                        .next_redo_label()
                        .map_or_else(|| "Redo  (Ctrl+Y)".to_owned(), |l| format!("Redo: {l}  (Ctrl+Y)"));
                    if ui
                        .add_enabled(history.can_redo(), egui::Button::new(redo_label))
                        .clicked()
                    {
                        ui_state.push_action(EditorAction::Redo);
                        ui.close_menu();
                    }

                    ui.separator();
                    let has_sel = ui_state.selected_entity.is_some();
                    if ui
                        .add_enabled(has_sel, egui::Button::new("Duplicate Selected  (Ctrl+D)"))
                        .clicked()
                    {
                        if let Some(e) = ui_state.selected_entity {
                            ui_state.push_action(EditorAction::DuplicateEntity(e));
                        }
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(has_sel, egui::Button::new("Delete Selected  (Del)"))
                        .clicked()
                    {
                        if let Some(e) = ui_state.selected_entity {
                            ui_state.push_action(EditorAction::DeleteEntity(e));
                        }
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Reset Active Camera  (R)").clicked() {
                        ui_state.push_action(EditorAction::ResetCamera);
                        ui.close_menu();
                    }
                });

                ui.menu_button("Project", |ui| {
                    ui.label(
                        RichText::new(format!("Project: {}", stats.project_name))
                            .color(theme::ACCENT_AMBER)
                            .strong(),
                    );
                    ui.label(RichText::new(format!("Scene: {}", scene.name)).weak());
                    ui.separator();
                    if ui.button("New Project...").clicked() {
                        ui_state.show_new_project_modal = true;
                        ui_state.project_status = None;
                        ui.close_menu();
                    }
                    if ui.button("Open Project...").clicked() {
                        ui_state.discovered_projects =
                            rustforge_project::ProjectManager::discover_projects("projects");
                        ui_state.show_open_project_modal = true;
                        ui_state.project_status = None;
                        ui.close_menu();
                    }
                    if ui.button("Save Project").clicked() {
                        ui_state.push_action(EditorAction::SaveProject);
                        ui.close_menu();
                    }
                    if ui.button("Project Settings & Scenes...").clicked() {
                        ui_state.show_project_settings_modal = true;
                        ui_state.project_settings_tab = ProjectSettingsTab::SettingsAndBuild;
                        ui_state.project_status = None;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .selectable_label(stats.workspace == WorkspaceMode::Mode2D, "Switch to 2D Workspace")
                        .clicked()
                    {
                        ui_state.push_action(EditorAction::SetWorkspace(WorkspaceMode::Mode2D));
                        ui.close_menu();
                    }
                    if ui
                        .selectable_label(stats.workspace == WorkspaceMode::Mode3D, "Switch to 3D Workspace")
                        .clicked()
                    {
                        ui_state.push_action(EditorAction::SetWorkspace(WorkspaceMode::Mode3D));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.checkbox(&mut { stats.lighting_2d_enabled }, "2D Dynamic Lighting (L)").clicked() {
                        ui_state.push_action(EditorAction::ToggleLighting2D);
                        ui.close_menu();
                    }
                    if ui.checkbox(&mut { stats.pixel_perfect_2d }, "2D Pixel-Perfect Camera (P)").clicked() {
                        ui_state.push_action(EditorAction::TogglePixelPerfect2D);
                        ui.close_menu();
                    }
                    if ui.checkbox(&mut { stats.skybox_3d_enabled }, "3D Procedural Skybox (B)").clicked() {
                        ui_state.push_action(EditorAction::ToggleSkybox3D);
                        ui.close_menu();
                    }
                    if ui.checkbox(&mut { stats.ortho_3d }, "3D Orthographic Projection (O)").clicked() {
                        ui_state.push_action(EditorAction::ToggleProjection3D);
                        ui.close_menu();
                    }
                });

                ui.menu_button("GameObject", |ui| {
                    if ui.button("Create Empty").clicked() {
                        ui_state.push_action(EditorAction::CreateGameObject {
                            kind: GameObjectKind::Empty,
                            parent: None,
                        });
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button("2D Object", |ui| {
                        for (label, kind) in [
                            ("Sprite", GameObjectKind::Sprite2D),
                            ("2D Camera", GameObjectKind::Camera2D),
                            ("2D Light", GameObjectKind::Light2D),
                        ] {
                            if ui.button(label).clicked() {
                                ui_state.push_action(EditorAction::CreateGameObject {
                                    kind,
                                    parent: None,
                                });
                                ui.close_menu();
                            }
                        }
                    });
                    ui.menu_button("3D Object", |ui| {
                        for (label, kind) in [
                            ("Cube", GameObjectKind::Cube3D),
                            ("Sphere", GameObjectKind::Sphere3D),
                            ("Plane", GameObjectKind::Plane3D),
                            ("Cylinder", GameObjectKind::Cylinder3D),
                            ("Capsule", GameObjectKind::Capsule3D),
                            ("3D Camera", GameObjectKind::Camera3D),
                        ] {
                            if ui.button(label).clicked() {
                                ui_state.push_action(EditorAction::CreateGameObject {
                                    kind,
                                    parent: None,
                                });
                                ui.close_menu();
                            }
                        }
                        ui.separator();
                        if ui.button("Imported GLB Pyramid").clicked() {
                            ui_state.push_action(EditorAction::SpawnGlbModelAt {
                                path: PathBuf::from("assets/models/pyramid.glb"),
                                position: Vec3::new(0.0, 0.0, 1.5),
                            });
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("Light", |ui| {
                        for (label, kind) in [
                            ("Directional Light", GameObjectKind::DirectionalLight3D),
                            ("Point Light", GameObjectKind::PointLight3D),
                            ("Spot Light", GameObjectKind::SpotLight3D),
                            ("2D Light", GameObjectKind::Light2D),
                        ] {
                            if ui.button(label).clicked() {
                                ui_state.push_action(EditorAction::CreateGameObject {
                                    kind,
                                    parent: None,
                                });
                                ui.close_menu();
                            }
                        }
                    });
                });

                ui.menu_button("Component", |ui| {
                    let sel = ui_state.selected_entity;
                    if sel.is_none() {
                        ui.label(RichText::new("Select an entity first").weak());
                    }
                    for (label, kind) in [
                        ("Add Sprite 2D", "sprite2d"),
                        ("Add Mesh 3D", "mesh3d"),
                        ("Add Light", "light"),
                        ("Add Camera", "camera"),
                        ("Add Audio Source", "audio"),
                    ] {
                        if ui.add_enabled(sel.is_some(), egui::Button::new(label)).clicked() {
                            if let Some(entity) = sel {
                                ui_state.push_action(EditorAction::AddComponent { entity, kind });
                            }
                            ui.close_menu();
                        }
                    }
                });

                ui.menu_button("Window", |ui| {
                    ui.checkbox(&mut ui_state.panels.hierarchy, "Hierarchy Panel");
                    ui.checkbox(&mut ui_state.panels.inspector, "Inspector Panel");
                    ui.checkbox(&mut ui_state.panels.bottom_dock, "Bottom Dock (Assets & Console)");
                    ui.checkbox(&mut ui_state.panels.stats_overlay, "Viewport FPS & Stats Overlay");
                    ui.checkbox(&mut ui_state.show_grid, "Viewport Grid (G)");
                    ui.separator();
                    if ui.button("Focus Asset Browser").clicked() {
                        ui_state.panels.bottom_dock = true;
                        ui_state.bottom_tab = BottomTab::AssetBrowser;
                        ui.close_menu();
                    }
                    if ui.button("Focus Console").clicked() {
                        ui_state.panels.bottom_dock = true;
                        ui_state.bottom_tab = BottomTab::Console;
                        ui.close_menu();
                    }
                });

                ui.menu_button("Help", |ui| {
                    if ui.button("Controls & Shortcuts").clicked() {
                        ui_state.show_controls_modal = true;
                        ui.close_menu();
                    }
                    if ui.button("About RustForge Engine").clicked() {
                        ui_state.show_about_modal = true;
                        ui.close_menu();
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{} v{}", info.name, info.version))
                            .color(theme::TEXT_MUTED)
                            .small(),
                    );
                });
            });
        });

    // --- Editor Toolbar ---
    egui::TopBottomPanel::top("rustforge_toolbar")
        .exact_height(36.0)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(Color32::from_rgb(26, 29, 38))
                .inner_margin(egui::Margin::symmetric(10, 5)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                // Save, Undo, Redo
                if ui
                    .button("Save")
                    .on_hover_text("Save active scene to projects/default_scene.ron (F5)")
                    .clicked()
                {
                    ui_state.push_action(EditorAction::SaveScene);
                }

                let undo_tip = history
                    .next_undo_label()
                    .map_or_else(|| "Nothing to undo (Ctrl+Z)".to_owned(), |l| format!("Undo: {l} (Ctrl+Z)"));
                if ui
                    .add_enabled(history.can_undo(), egui::Button::new("Undo"))
                    .on_hover_text(undo_tip)
                    .clicked()
                {
                    ui_state.push_action(EditorAction::Undo);
                }

                let redo_tip = history
                    .next_redo_label()
                    .map_or_else(|| "Nothing to redo (Ctrl+Y)".to_owned(), |l| format!("Redo: {l} (Ctrl+Y)"));
                if ui
                    .add_enabled(history.can_redo(), egui::Button::new("Redo"))
                    .on_hover_text(redo_tip)
                    .clicked()
                {
                    ui_state.push_action(EditorAction::Redo);
                }

                ui.separator();

                // Transform tool selector (1 / 2 / 3)
                for (shortcut, tool) in [
                    ("1", EditorTool::Move),
                    ("2", EditorTool::Rotate),
                    ("3", EditorTool::Scale),
                ] {
                    let active = ui_state.active_tool == tool;
                    let btn = egui::Button::new(tool.label()).fill(if active {
                        theme::ACCENT_BLUE
                    } else {
                        theme::BG_CONTROL
                    });
                    if ui
                        .add(btn)
                        .on_hover_text(format!("{} Gizmo Tool ({shortcut})", tool.label()))
                        .clicked()
                    {
                        ui_state.active_tool = tool;
                    }
                }

                ui.separator();

                // Simulation Play / Pause / Resume / Stop controls (isolated rustforge-runtime)
                let is_playing = ui_state.sim_state == SimulationState::Playing;
                let is_paused = ui_state.sim_state == SimulationState::Paused;
                let is_active = is_playing || is_paused;

                let play_label = if is_paused {
                    "Resume"
                } else if is_playing {
                    "Playing"
                } else {
                    "Play (F6)"
                };
                let play_btn = egui::Button::new(play_label).fill(if is_playing {
                    Color32::from_rgb(24, 130, 68)
                } else if is_paused {
                    Color32::from_rgb(30, 110, 170)
                } else {
                    theme::BG_CONTROL
                });
                if ui
                    .add(play_btn)
                    .on_hover_text(
                        "Start isolated Play Mode runtime (F6) or Resume paused simulation",
                    )
                    .clicked()
                {
                    ui_state.push_action(EditorAction::PlaySimulation);
                }

                let pause_btn = egui::Button::new("Pause").fill(if is_paused {
                    Color32::from_rgb(180, 115, 18)
                } else {
                    theme::BG_CONTROL
                });
                if ui
                    .add_enabled(is_playing, pause_btn)
                    .on_hover_text("Pause runtime simulation while preserving live state")
                    .clicked()
                {
                    ui_state.push_action(EditorAction::PauseSimulation);
                }

                let stop_btn = egui::Button::new("Stop").fill(if is_active {
                    Color32::from_rgb(150, 42, 48)
                } else {
                    theme::BG_CONTROL
                });
                if ui
                    .add_enabled(is_active, stop_btn)
                    .on_hover_text("Stop runtime and restore untouched original editor scene")
                    .clicked()
                {
                    ui_state.push_action(EditorAction::StopSimulation);
                }

                ui.separator();

                // Quick physics impulse test button
                let impulse_label = match stats.workspace {
                    WorkspaceMode::Mode2D => "Jump (Space)",
                    WorkspaceMode::Mode3D => "Bounce (Space)",
                };
                if ui.button(impulse_label).clicked() {
                    ui_state.push_action(EditorAction::TriggerPhysicsImpulse);
                }

                ui.separator();

                // Master audio mute & volume control
                let mute_label = if stats.audio_muted { "Muted" } else { "Audio" };
                let mute_btn = egui::Button::new(mute_label).fill(if stats.audio_muted {
                    Color32::from_rgb(130, 42, 42)
                } else {
                    theme::BG_CONTROL
                });
                if ui
                    .add(mute_btn)
                    .on_hover_text(if stats.audio_available {
                        "Toggle master audio mute (Kira)"
                    } else {
                        "Audio device unavailable (silent mode)"
                    })
                    .clicked()
                {
                    ui_state.push_action(EditorAction::SetAudioMuted(!stats.audio_muted));
                }
                let mut vol = stats.audio_volume;
                if ui
                    .add(
                        egui::Slider::new(&mut vol, 0.0..=1.0)
                            .show_value(false)
                            .trailing_fill(true),
                    )
                    .on_hover_text(format!("Master Volume: {:.0}%", vol * 100.0))
                    .changed()
                {
                    ui_state.push_action(EditorAction::SetMasterVolume(vol));
                }

                // Right-aligned 2D / 3D Workspace Switcher
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let is_3d = stats.workspace == WorkspaceMode::Mode3D;
                    let is_2d = stats.workspace == WorkspaceMode::Mode2D;

                    if ui
                        .add(egui::Button::new("3D Workspace").fill(if is_3d {
                            theme::ACCENT_BLUE
                        } else {
                            theme::BG_CONTROL
                        }))
                        .on_hover_text("Switch to 3D Workspace (F2)")
                        .clicked()
                    {
                        ui_state.push_action(EditorAction::SetWorkspace(WorkspaceMode::Mode3D));
                    }

                    if ui
                        .add(egui::Button::new("2D Workspace").fill(if is_2d {
                            theme::ACCENT_AMBER
                        } else {
                            theme::BG_CONTROL
                        }))
                        .on_hover_text("Switch to 2D Workspace (F2)")
                        .clicked()
                    {
                        ui_state.push_action(EditorAction::SetWorkspace(WorkspaceMode::Mode2D));
                    }
                });
            });
        });
}

/// Draws optional modal windows opened from the `Help` menu.
pub fn draw_modals(ctx: &egui::Context, ui_state: &mut EditorUiState, info: EngineInfo) {
    if ui_state.show_controls_modal {
        egui::Window::new("Controls & Shortcuts")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut ui_state.show_controls_modal)
            .show(ctx, |ui| {
                ui.label(RichText::new("Editor Interactions").strong());
                ui.label("Left-Click in Viewport — Pick / Select 2D or 3D Object");
                ui.label("1 / 2 / 3 — Switch Move / Rotate / Scale Transform Gizmo");
                ui.label("Drag Colored Gizmo Handles — Move / Rotate / Scale Live");
                ui.label("G — Toggle Grid | X — Toggle Grid Snap");
                ui.label("Ctrl+Z / Ctrl+Y — Undo / Redo Scene Changes");
                ui.label("Ctrl+D — Duplicate Selected | Del — Delete Selected");
                ui.label("Drag Asset -> Viewport — Spawn .glb / .png or Load .ron");
                ui.label("Drag Hierarchy Row -> Row — Reparent Entity");
                ui.separator();
                ui.label(RichText::new("Camera & Simulation").strong());
                ui.label("F2 — Switch 2D/3D Workspace | F5/F9 — Save/Load Scene");
                ui.label("Right-Drag / Arrows / Q,E — Orbit 3D Camera");
                ui.label("Middle-Drag / WASD — Pan Camera | Scroll — Zoom");
                ui.label("Space — Jump 2D Slime / Bounce 3D Sphere | R — Reset Cam");
            });
    }

    if ui_state.show_about_modal {
        egui::Window::new("About RustForge Engine")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut ui_state.show_about_modal)
            .show(ctx, |ui| {
                ui.heading(format!("{} v{}", info.name, info.version));
                ui.label("Custom Modular 2D & 3D Game Engine built in Rust.");
                ui.separator();
                ui.label("Graphics: wgpu 24 + winit 0.30 + WGSL (2D Batching & 3D Cook-Torrance PBR)");
                ui.label("Physics: Rapier2D 0.22 + Rapier3D 0.22");
                ui.label("Editor UI: egui 0.31 + egui-wgpu + egui-winit (Picking, Gizmos, Undo/Redo)");
                ui.label(format!("Target: {} ({})", info.target_os, info.target_arch));
            });
    }
}
