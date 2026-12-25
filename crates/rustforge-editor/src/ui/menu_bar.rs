//! Main Menu Bar (`File`, `Edit`, `Project`, `GameObject`, `Component`, `Window`, `Help`),
//! editor Toolbar (including real Undo/Redo, Move/Rotate/Scale, Play/Pause/Stop, and 2D/3D switcher),
//! and Help/About modal windows.

use std::path::PathBuf;

use egui::{Color32, RichText};
use rustforge_core::{EngineInfo, Vec3, WorkspaceMode};
use rustforge_scene::{GameObjectKind, Scene};

use crate::history::UndoHistory;
use crate::ui::dock::{EditorTab, close_tab, focus_or_open_tab, is_tab_open};
use crate::ui::theme;
use crate::ui::{
    EditorAction, EditorTool, EditorUiState, ProjectSettingsTab, SimulationState, ViewportStats,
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
                    if ui.button("Save Scene  (Ctrl+S)").clicked() {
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
                    if ui.button("Build & Export Game...").clicked() {
                        ui_state.show_export_modal = true;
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
                    if ui.button("Focus Selected  (F)").clicked() {
                        ui_state.push_action(EditorAction::FocusSelectedEntity);
                        ui.close_menu();
                    }
                    if ui.button("Reset Active Camera  (Shift+R)").clicked() {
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
                    if ui.button("Project Hub & Templates...").clicked() {
                        ui_state.refresh_discovered_projects();
                        ui_state.hub_tab = crate::ui::HubTab::Projects;
                        ui_state.show_project_hub = true;
                        ui_state.project_status = None;
                        ui.close_menu();
                    }
                    if ui.button("New Project (Templates)...").clicked() {
                        ui_state.hub_tab = crate::ui::HubTab::Templates;
                        ui_state.show_project_hub = true;
                        ui_state.project_status = None;
                        ui.close_menu();
                    }
                    if ui.button("Open Project...").clicked() {
                        ui_state.refresh_discovered_projects();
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
                    if ui.button("Build & Export Game...").clicked() {
                        ui_state.show_export_modal = true;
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
                    if ui.checkbox(&mut { stats.shadows_3d_enabled }, "3D PCF Shadows").clicked() {
                        ui_state.push_action(EditorAction::ToggleShadows3D);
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
                        ("Add ForgeScript (.rf)", "script"),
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
                    for tab in EditorTab::ALL {
                        let mut open = is_tab_open(&ui_state.dock_state, tab);
                        if ui.checkbox(&mut open, tab.title()).changed() {
                            if open {
                                focus_or_open_tab(&mut ui_state.dock_state, tab);
                            } else {
                                close_tab(&mut ui_state.dock_state, tab);
                            }
                            ui_state.layout_dirty = true;
                        }
                    }
                    ui.separator();
                    ui.checkbox(&mut ui_state.panels.stats_overlay, "Viewport FPS & Stats Overlay");
                    ui.checkbox(&mut ui_state.show_profiler_window, "Performance Profiler");
                    ui.checkbox(&mut ui_state.show_grid, "Viewport Grid (G)");
                    ui.separator();
                    if ui.button("Reset Layout").clicked() {
                        ui_state.push_action(EditorAction::ResetLayout);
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
                        RichText::new(format!("{} {}", info.name, theme::DISPLAY_VERSION))
                            .color(theme::TEXT_MUTED)
                            .small(),
                    );
                });
            });
        });

    // --- Unity-style Toolbar: Left = Transform Tools (Q/W/E/R), Center = 2D | 3D | Script, Right = Play/Pause/Stop ---
    egui::TopBottomPanel::top("rustforge_toolbar")
        .min_height(34.0)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(theme::BG_PANEL)
                .inner_margin(egui::Margin::symmetric(theme::SPACE_SM as i8, theme::SPACE_XS as i8)),
        )
        .show(ctx, |ui| {
            let draw_left_tools = |ui: &mut egui::Ui, ui_state: &mut EditorUiState| {
                // Transform tools: Q Pan, W Move, E Rotate, R Scale
                for (shortcut, tool) in [
                    ("Q", EditorTool::Pan),
                    ("W", EditorTool::Move),
                    ("E", EditorTool::Rotate),
                    ("R", EditorTool::Scale),
                ] {
                    let active = ui_state.active_tool == tool;
                    let label = if active {
                        RichText::new(tool.label()).color(Color32::WHITE)
                    } else {
                        RichText::new(tool.label())
                    };
                    let btn = egui::Button::new(label).fill(if active {
                        theme::ACCENT_BLUE
                    } else {
                        theme::BG_CONTROL
                    });
                    if ui
                        .add(btn)
                        .on_hover_text(format!("{} Tool ({shortcut})", tool.label()))
                        .clicked()
                    {
                        ui_state.active_tool = tool;
                    }
                }

                ui.separator();
                if ui
                    .button("Save")
                    .on_hover_text("Save active scene (Ctrl+S)")
                    .clicked()
                {
                    ui_state.push_action(EditorAction::SaveScene);
                }

                let undo_tip = history.next_undo_label().map_or_else(
                    || "Nothing to undo (Ctrl+Z)".to_owned(),
                    |l| format!("Undo: {l} (Ctrl+Z)"),
                );
                if ui
                    .add_enabled(history.can_undo(), egui::Button::new("Undo"))
                    .on_hover_text(undo_tip)
                    .clicked()
                {
                    ui_state.push_action(EditorAction::Undo);
                }

                let redo_tip = history.next_redo_label().map_or_else(
                    || "Nothing to redo (Ctrl+Y)".to_owned(),
                    |l| format!("Redo: {l} (Ctrl+Y)"),
                );
                if ui
                    .add_enabled(history.can_redo(), egui::Button::new("Redo"))
                    .on_hover_text(redo_tip)
                    .clicked()
                {
                    ui_state.push_action(EditorAction::Redo);
                }
            };

            let draw_center_switcher = |ui: &mut egui::Ui, ui_state: &mut EditorUiState| {
                let is_script = ui_state.script_editor_active;
                let is_3d = !is_script && stats.workspace == WorkspaceMode::Mode3D;
                let is_2d = !is_script && stats.workspace == WorkspaceMode::Mode2D;

                let btn_2d_txt = if is_2d {
                    RichText::new("2D").color(Color32::WHITE).strong()
                } else {
                    RichText::new("2D")
                };
                if ui
                    .add(egui::Button::new(btn_2d_txt).fill(if is_2d {
                        theme::ACCENT_BLUE
                    } else {
                        theme::BG_CONTROL
                    }))
                    .on_hover_text("2D Workspace (Ctrl+1)")
                    .clicked()
                {
                    ui_state.script_editor_active = false;
                    ui_state.push_action(EditorAction::SetWorkspace(WorkspaceMode::Mode2D));
                }

                let btn_3d_txt = if is_3d {
                    RichText::new("3D").color(Color32::WHITE).strong()
                } else {
                    RichText::new("3D")
                };
                if ui
                    .add(egui::Button::new(btn_3d_txt).fill(if is_3d {
                        theme::ACCENT_BLUE
                    } else {
                        theme::BG_CONTROL
                    }))
                    .on_hover_text("3D Workspace (Ctrl+2)")
                    .clicked()
                {
                    ui_state.script_editor_active = false;
                    ui_state.push_action(EditorAction::SetWorkspace(WorkspaceMode::Mode3D));
                }

                let btn_script_txt = if is_script {
                    RichText::new("Script").color(Color32::WHITE).strong()
                } else {
                    RichText::new("Script")
                };
                if ui
                    .add(egui::Button::new(btn_script_txt).fill(if is_script {
                        theme::ACCENT_BLUE
                    } else {
                        theme::BG_CONTROL
                    }))
                    .on_hover_text("Script Workspace (Ctrl+3)")
                    .clicked()
                {
                    ui_state.script_editor_active = !ui_state.script_editor_active;
                }
            };

            let draw_right_play = |ui: &mut egui::Ui, ui_state: &mut EditorUiState| {
                let is_playing = ui_state.sim_state == SimulationState::Playing;
                let is_paused = ui_state.sim_state == SimulationState::Paused;
                let is_active = is_playing || is_paused;

                let play_label = if is_paused {
                    "Resume"
                } else if is_playing {
                    "Playing"
                } else {
                    "Play"
                };
                let play_btn = egui::Button::new(
                    RichText::new(play_label).color(if is_playing || is_paused {
                        Color32::WHITE
                    } else {
                        theme::TEXT_PRIMARY
                    }),
                )
                .fill(if is_playing {
                    theme::ACCENT_BLUE
                } else if is_paused {
                    theme::ACCENT_BLUE_ACTIVE
                } else {
                    theme::BG_CONTROL
                });
                if ui
                    .add(play_btn)
                    .on_hover_text("Play / Resume isolated runtime (Ctrl+P)")
                    .clicked()
                {
                    ui_state.push_action(EditorAction::PlaySimulation);
                }

                let pause_btn = egui::Button::new("Pause").fill(if is_paused {
                    theme::ACCENT_BLUE
                } else {
                    theme::BG_CONTROL
                });
                if ui
                    .add_enabled(is_playing, pause_btn)
                    .on_hover_text("Pause simulation")
                    .clicked()
                {
                    ui_state.push_action(EditorAction::PauseSimulation);
                }

                let stop_btn = egui::Button::new("Stop").fill(if is_active {
                    theme::BTN_DANGER
                } else {
                    theme::BG_CONTROL
                });
                if ui
                    .add_enabled(is_active, stop_btn)
                    .on_hover_text("Stop simulation and restore original scene")
                    .clicked()
                {
                    ui_state.push_action(EditorAction::StopSimulation);
                }

                ui.separator();

                let mute_label = if stats.audio_muted { "Muted" } else { "Audio" };
                if ui
                    .add(egui::Button::new(mute_label).fill(if stats.audio_muted {
                        theme::BTN_DANGER
                    } else {
                        theme::BG_CONTROL
                    }))
                    .on_hover_text("Toggle master audio mute")
                    .clicked()
                {
                    ui_state.push_action(EditorAction::SetAudioMuted(!stats.audio_muted));
                }

                if ui
                    .button("Hub")
                    .on_hover_text("Open Project Hub")
                    .clicked()
                {
                    ui_state.refresh_discovered_projects();
                    ui_state.show_project_hub = true;
                }
            };

            if ui.available_width() >= 960.0 {
                ui.columns(3, |cols| {
                    cols[0].horizontal(|ui| draw_left_tools(ui, ui_state));
                    cols[1].with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.horizontal(|ui| draw_center_switcher(ui, ui_state));
                    });
                    cols[2].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Draw right group in left-to-right order inside right-aligned container
                        ui.horizontal(|ui| draw_right_play(ui, ui_state));
                    });
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    draw_left_tools(ui, ui_state);
                    ui.separator();
                    draw_center_switcher(ui, ui_state);
                    ui.separator();
                    draw_right_play(ui, ui_state);
                });
            }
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
                ui.label(RichText::new("Unity-Style Shortcuts").strong());
                ui.label("Q / W / E / R — Pan / Move / Rotate / Scale Tool");
                ui.label("F — Focus / Frame Selected Object");
                ui.label("F2 — Rename Selected Object in Hierarchy");
                ui.label("Ctrl+P — Play / Stop (in 2D/3D Workspace)");
                ui.label("Ctrl+S — Save Scene (or Save Script in Script Mode)");
                ui.label("Ctrl+D — Duplicate | Del — Delete | Ctrl+Z/Y — Undo/Redo");
                ui.label("Ctrl+1 / Ctrl+2 / Ctrl+3 — Switch 2D / 3D / Script Workspace");
                ui.label("G — Toggle Grid | X — Toggle Grid Snap");
                ui.separator();
                ui.label(RichText::new("Scene Camera Navigation").strong());
                ui.label("Right-Drag + WASD/QE — Fly & Look Camera (3D/2D)");
                ui.label("Left-Drag (with Q Pan) or Middle-Drag — Pan Camera");
                ui.label("Scroll Wheel — Zoom | Shift+R — Reset Camera");
                ui.separator();
                ui.label(RichText::new("Script Editor (VS Code Mode)").strong());
                ui.label("Ctrl+P — Quick Open Project File (does not trigger Play)");
                ui.label("Ctrl+S — Save | Ctrl+F — Find | Ctrl+H — Replace");
                ui.label("Ctrl+/ — Toggle Line Comment | Ctrl+Space — Autocomplete");
                ui.label("Ctrl+Z / Ctrl+Y — Undo / Redo | Ctrl+B — Explorer | Ctrl+J — Panel");
            });
    }

    if ui_state.show_about_modal {
        egui::Window::new("About RustForge Engine")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut ui_state.show_about_modal)
            .show(ctx, |ui| {
                ui.heading(format!("{} {}", info.name, theme::DISPLAY_VERSION));
                ui.label("Custom Modular 2D & 3D Game Engine built in Rust.");
                ui.separator();
                ui.label("Graphics: wgpu 24 + winit 0.30 + WGSL (2D Batching & 3D Cook-Torrance PBR)");
                ui.label("Physics: Rapier2D 0.22 + Rapier3D 0.22");
                ui.label("Editor UI: egui 0.31 + egui-wgpu + egui-winit (Picking, Gizmos, Undo/Redo)");
                ui.label(format!("Target: {} ({})", info.target_os, info.target_arch));
            });
    }
}
