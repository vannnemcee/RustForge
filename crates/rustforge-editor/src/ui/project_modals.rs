//! Native `egui` modal windows for Project Creation, Project Opening, Project/Build
//! Settings editing, and Multi-Scene Management (`rustforge-project`).

use std::path::PathBuf;

use egui::{CornerRadius, Margin, RichText};
use rustforge_core::WorkspaceMode;
use rustforge_project::{ExportLogLevel, Project, TargetPlatform};

use crate::ui::theme;
use crate::ui::{EditorAction, EditorUiState, ProjectSettingsTab};

/// Draws the New Project, Open Project, and Project Settings / Scenes modal windows.
pub fn draw_project_modals(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    project: &mut Project,
    active_scene_rel: &str,
) {
    draw_new_project_modal(ctx, ui_state);
    draw_open_project_modal(ctx, ui_state);
    draw_project_settings_modal(ctx, ui_state, project, active_scene_rel);
    draw_export_modal(ctx, ui_state, project);
}

fn draw_new_project_modal(ctx: &egui::Context, ui_state: &mut EditorUiState) {
    if !ui_state.show_new_project_modal {
        return;
    }

    let mut open = ui_state.show_new_project_modal;
    let mut close_requested = false;
    egui::Window::new("New RustForge Project")
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .open(&mut open)
        .show(ctx, |ui| {
            egui::Grid::new("new_project_grid")
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Project Name");
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.new_project_name)
                            .hint_text("My Awesome Game")
                            .desired_width(220.0),
                    );
                    ui.end_row();

                    ui.label("Author");
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.new_project_author)
                            .hint_text("Your Name / Studio")
                            .desired_width(220.0),
                    );
                    ui.end_row();

                    ui.label("Default Workspace");
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut ui_state.new_project_mode,
                            WorkspaceMode::Mode2D,
                            "2D Workspace",
                        );
                        ui.selectable_value(
                            &mut ui_state.new_project_mode,
                            WorkspaceMode::Mode3D,
                            "3D Workspace",
                        );
                    });
                    ui.end_row();
                });

            ui.add_space(4.0);
            ui.checkbox(
                &mut ui_state.new_project_starter_scene,
                "Include default 2D + 3D starter sandbox scene",
            );

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let valid = !ui_state.new_project_name.trim().is_empty();
                if ui
                    .add_enabled(
                        valid,
                        egui::Button::new("Create Project").fill(theme::ACCENT_BLUE),
                    )
                    .clicked()
                {
                    ui_state.push_action(EditorAction::CreateProject {
                        name: ui_state.new_project_name.trim().to_owned(),
                        author: ui_state.new_project_author.trim().to_owned(),
                        default_workspace: ui_state.new_project_mode,
                        use_starter_scene: ui_state.new_project_starter_scene,
                    });
                }
                if ui.button("Cancel").clicked() {
                    close_requested = true;
                }
            });

            draw_project_status_banner(ui, ui_state.project_status.as_ref());
        });
    ui_state.show_new_project_modal = open && !close_requested;
}

fn draw_open_project_modal(ctx: &egui::Context, ui_state: &mut EditorUiState) {
    if !ui_state.show_open_project_modal {
        return;
    }

    let mut open = ui_state.show_open_project_modal;
    let mut close_requested = false;
    egui::Window::new("Open RustForge Project")
        .collapsible(false)
        .resizable(true)
        .default_width(440.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .open(&mut open)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Discovered Projects in projects/").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Refresh").clicked() {
                        ui_state.refresh_discovered_projects();
                    }
                });
            });
            ui.separator();

            let projects = ui_state.discovered_projects.clone();
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    if projects.is_empty() {
                        ui.label(
                            RichText::new("No projects found in projects/ yet.")
                                .color(theme::TEXT_MUTED),
                        );
                    }
                    for summary in &projects {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&summary.name).strong());
                            ui.label(
                                RichText::new(format!(
                                    "v{} | {} | {} scene(s)",
                                    summary.version, summary.default_workspace, summary.scene_count
                                ))
                                .color(theme::TEXT_MUTED)
                                .small(),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add(egui::Button::new("Open").fill(theme::ACCENT_BLUE))
                                        .clicked()
                                    {
                                        ui_state.push_action(EditorAction::OpenProjectDir(
                                            summary.root_dir.clone(),
                                        ));
                                        close_requested = true;
                                    }
                                },
                            );
                        });
                        ui.separator();
                    }
                });

            ui.add_space(6.0);
            ui.label("Or open a project folder path containing rustforge.ron:");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut ui_state.open_project_path)
                        .hint_text(r"projects\my_game")
                        .desired_width(300.0),
                );
                if ui
                    .add_enabled(
                        !ui_state.open_project_path.trim().is_empty(),
                        egui::Button::new("Open Path"),
                    )
                    .clicked()
                {
                    let trimmed = ui_state.open_project_path.trim().trim_matches('"');
                    ui_state.push_action(EditorAction::OpenProjectDir(PathBuf::from(trimmed)));
                }
            });

            draw_project_status_banner(ui, ui_state.project_status.as_ref());
        });
    ui_state.show_open_project_modal = open && !close_requested;
}

fn draw_project_settings_modal(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    project: &mut Project,
    active_scene_rel: &str,
) {
    if !ui_state.show_project_settings_modal {
        return;
    }

    let mut open = ui_state.show_project_settings_modal;
    let mut close_requested = false;
    egui::Window::new(format!("Project Settings — {}", project.manifest.name))
        .collapsible(false)
        .resizable(true)
        .default_width(470.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .open(&mut open)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut ui_state.project_settings_tab,
                    ProjectSettingsTab::SettingsAndBuild,
                    "Settings & Build",
                );
                ui.selectable_value(
                    &mut ui_state.project_settings_tab,
                    ProjectSettingsTab::Scenes,
                    "Project Scenes",
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(project.root_dir.to_string_lossy().as_ref())
                            .color(theme::TEXT_MUTED)
                            .monospace()
                            .small(),
                    );
                });
            });
            ui.separator();

            match ui_state.project_settings_tab {
                ProjectSettingsTab::SettingsAndBuild => {
                    egui::Grid::new("project_settings_grid")
                        .num_columns(2)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Project Name");
                            ui.text_edit_singleline(&mut project.manifest.name);
                            ui.end_row();

                            ui.label("Version");
                            ui.text_edit_singleline(&mut project.manifest.version);
                            ui.end_row();

                            ui.label("Author");
                            ui.text_edit_singleline(&mut project.manifest.author);
                            ui.end_row();

                            ui.label("Window Title");
                            ui.text_edit_singleline(&mut project.manifest.settings.window_title);
                            ui.end_row();

                            ui.label("Window Resolution");
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::DragValue::new(&mut project.manifest.settings.window_width)
                                        .range(320..=3840)
                                        .prefix("W: "),
                                );
                                ui.add(
                                    egui::DragValue::new(&mut project.manifest.settings.window_height)
                                        .range(240..=2160)
                                        .prefix("H: "),
                                );
                            });
                            ui.end_row();

                            ui.label("Default Workspace");
                            ui.horizontal(|ui| {
                                ui.selectable_value(
                                    &mut project.manifest.settings.default_workspace,
                                    WorkspaceMode::Mode2D,
                                    "2D",
                                );
                                ui.selectable_value(
                                    &mut project.manifest.settings.default_workspace,
                                    WorkspaceMode::Mode3D,
                                    "3D",
                                );
                            });
                            ui.end_row();

                            ui.label("Startup Scene");
                            let scenes = project.list_scene_files();
                            egui::ComboBox::from_id_salt("startup_scene_combo")
                                .selected_text(&project.manifest.settings.startup_scene)
                                .show_ui(ui, |ui| {
                                    for s in &scenes {
                                        ui.selectable_value(
                                            &mut project.manifest.settings.startup_scene,
                                            s.clone(),
                                            s,
                                        );
                                    }
                                });
                            ui.end_row();

                            ui.label("VSync");
                            ui.checkbox(&mut project.manifest.settings.vsync, "Enabled");
                            ui.end_row();

                            ui.label("Build Executable Name");
                            ui.text_edit_singleline(&mut project.manifest.build.executable_name);
                            ui.end_row();

                            ui.label("Build Output Folder");
                            ui.text_edit_singleline(&mut project.manifest.build.output_dir);
                            ui.end_row();

                            ui.label("Target Platform");
                            egui::ComboBox::from_id_salt("target_platform_combo")
                                .selected_text(project.manifest.build.target_platform.label())
                                .show_ui(ui, |ui| {
                                    for plat in [TargetPlatform::WindowsX64, TargetPlatform::LinuxX64]
                                    {
                                        ui.selectable_value(
                                            &mut project.manifest.build.target_platform,
                                            plat,
                                            plat.label(),
                                        );
                                    }
                                });
                            ui.end_row();

                            ui.label("Build Profile");
                            ui.checkbox(
                                &mut project.manifest.build.release_mode,
                                "Release Optimized",
                            );
                            ui.end_row();
                        });

                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(egui::Button::new("Save Project Settings").fill(theme::ACCENT_BLUE))
                            .clicked()
                        {
                            ui_state.push_action(EditorAction::SaveProject);
                        }
                        if ui.button("Close").clicked() {
                            close_requested = true;
                        }
                    });
                }
                ProjectSettingsTab::Scenes => {
                    ui.label(RichText::new("Registered Scenes in Project").strong());
                    ui.add_space(4.0);

                    let scenes = project.list_scene_files();
                    egui::ScrollArea::vertical()
                        .max_height(160.0)
                        .show(ui, |ui| {
                            for rel in &scenes {
                                let is_active = rel == active_scene_rel;
                                let is_startup = rel == &project.manifest.settings.startup_scene;
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(rel)
                                            .monospace()
                                            .color(if is_active {
                                                theme::ACCENT_GREEN
                                            } else {
                                                theme::TEXT_PRIMARY
                                            }),
                                    );
                                    if is_active {
                                        ui.colored_label(theme::ACCENT_GREEN, "[ACTIVE]");
                                    }
                                    if is_startup {
                                        ui.colored_label(theme::ACCENT_AMBER, "[STARTUP]");
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if !is_active && ui.small_button("Open").clicked() {
                                                ui_state.push_action(
                                                    EditorAction::OpenProjectScene(rel.clone()),
                                                );
                                            }
                                            if !is_startup
                                                && ui.small_button("Set Startup").clicked()
                                            {
                                                project.manifest.settings.startup_scene =
                                                    rel.clone();
                                                ui_state.push_action(EditorAction::SaveProject);
                                            }
                                        },
                                    );
                                });
                                ui.separator();
                            }
                        });

                    ui.add_space(8.0);
                    ui.label(RichText::new("Create New Scene").strong());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut ui_state.new_scene_name)
                                .hint_text("Level 2")
                                .desired_width(180.0),
                        );
                        ui.selectable_value(
                            &mut ui_state.new_scene_mode,
                            WorkspaceMode::Mode2D,
                            "2D",
                        );
                        ui.selectable_value(
                            &mut ui_state.new_scene_mode,
                            WorkspaceMode::Mode3D,
                            "3D",
                        );
                        if ui
                            .add_enabled(
                                !ui_state.new_scene_name.trim().is_empty(),
                                egui::Button::new("+ Create Scene").fill(theme::ACCENT_BLUE),
                            )
                            .clicked()
                        {
                            ui_state.push_action(EditorAction::CreateProjectScene {
                                name: ui_state.new_scene_name.trim().to_owned(),
                                mode: ui_state.new_scene_mode,
                            });
                            ui_state.new_scene_name.clear();
                        }
                    });
                }
            }

            draw_project_status_banner(ui, ui_state.project_status.as_ref());
        });
    ui_state.show_project_settings_modal = open && !close_requested;
}

fn draw_export_modal(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    project: &mut Project,
) {
    if !ui_state.show_export_modal {
        return;
    }

    let mut open = ui_state.show_export_modal;
    let mut close_requested = false;
    egui::Window::new(format!("Build & Export — {}", project.manifest.name))
        .collapsible(false)
        .resizable(true)
        .default_width(520.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .open(&mut open)
        .show(ctx, |ui| {
            egui::Grid::new("export_settings_grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Target Platform");
                    egui::ComboBox::from_id_salt("export_target_platform")
                        .selected_text(project.manifest.build.target_platform.label())
                        .show_ui(ui, |ui| {
                            for plat in [TargetPlatform::WindowsX64, TargetPlatform::LinuxX64] {
                                ui.selectable_value(
                                    &mut project.manifest.build.target_platform,
                                    plat,
                                    plat.label(),
                                );
                            }
                        });
                    ui.end_row();

                    ui.label("Executable Name");
                    ui.text_edit_singleline(&mut project.manifest.build.executable_name);
                    ui.end_row();

                    ui.label("Output Folder");
                    ui.text_edit_singleline(&mut project.manifest.build.output_dir);
                    ui.end_row();

                    ui.label("Startup Scene");
                    ui.label(
                        RichText::new(&project.manifest.settings.startup_scene)
                            .monospace()
                            .color(theme::ACCENT_AMBER),
                    );
                    ui.end_row();

                    ui.label("Build Profile");
                    ui.checkbox(
                        &mut project.manifest.build.release_mode,
                        "Release Optimized (slower compile, faster exe)",
                    );
                    ui.end_row();

                    ui.label("Asset Packaging");
                    ui.checkbox(
                        &mut project.manifest.build.include_default_assets,
                        "Bundle shared engine assets/ alongside project assets",
                    );
                    ui.end_row();
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Export Standalone Game").color(theme::TEXT_ON_ACCENT),
                        )
                        .fill(theme::ACCENT_BLUE),
                    )
                    .clicked()
                {
                    ui_state.push_action(EditorAction::ExportProjectBuild);
                }
                if ui.button("Save Build Settings").clicked() {
                    ui_state.push_action(EditorAction::SaveProject);
                }
                if ui.button("Close").clicked() {
                    close_requested = true;
                }
            });

            if let Some(report) = &ui_state.last_export_report {
                ui.add_space(8.0);
                ui.separator();
                let (status_lbl, status_col) = if report.success {
                    (
                        format!(
                            "EXPORT SUCCEEDED — {} files ({:.2} MB) -> {}",
                            report.files_packaged,
                            report.total_bytes as f64 / (1024.0 * 1024.0),
                            report.executable_path.display()
                        ),
                        theme::ACCENT_GREEN,
                    )
                } else {
                    (
                        format!(
                            "EXPORT FAILED — {}",
                            report.error.as_deref().unwrap_or("Unknown error")
                        ),
                        theme::ACCENT_RED,
                    )
                };
                ui.label(RichText::new(status_lbl).color(status_col).strong());
                ui.add_space(4.0);

                ui.label(RichText::new("Build & Packaging Logs:").color(theme::TEXT_MUTED).small());
                egui::ScrollArea::vertical()
                    .id_salt("export_logs_scroll")
                    .max_height(150.0)
                    .show(ui, |ui| {
                        for entry in &report.logs {
                            let col = match entry.level {
                                ExportLogLevel::Info => theme::ACCENT_BLUE,
                                ExportLogLevel::Warn => theme::ACCENT_AMBER,
                                ExportLogLevel::Error => theme::ACCENT_RED,
                            };
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format!("[{}]", entry.level.tag()))
                                        .color(col)
                                        .monospace()
                                        .small()
                                        .strong(),
                                );
                                ui.label(RichText::new(&entry.message).monospace().small());
                            });
                        }
                    });
            }
        });
    ui_state.show_export_modal = open && !close_requested;
}

fn draw_project_status_banner(ui: &mut egui::Ui, status: Option<&(bool, String)>) {
    if let Some((ok, msg)) = status {
        ui.add_space(6.0);
        egui::Frame::NONE
            .fill(if *ok {
                theme::with_alpha(theme::ACCENT_GREEN, 40)
            } else {
                theme::BG_ERROR_BANNER
            })
            .corner_radius(CornerRadius::same(theme::RADIUS_MD))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.colored_label(
                    if *ok {
                        theme::ACCENT_GREEN
                    } else {
                        theme::ACCENT_RED
                    },
                    msg,
                );
            });
    }
}
