//! Compact, tool-dense RustForge Project Hub (Fase 4):
//! - Uses exclusively unified tokens from [`crate::ui::theme`] (`#1E1E1E`, `#252526`, `#3C3C3C`,
//!   `#3F3F46`, `#CCCCCC`, single accent `#3B78C2`, 4 px spacing multiples, 13 px text, max 3 px radius)
//! - Compact project table sorted by last-opened timestamp with safe Delete confirmation
//! - Compact 5-template project creation form gated by real online Starter Assets packages

use egui::{Color32, CornerRadius, Margin, RichText, Sense, Stroke, Vec2};
use rustforge_core::{EngineInfo, WorkspaceMode};
use rustforge_project::{Project, ProjectTemplate};

use crate::asset_packs::OFFICIAL_ASSETS_BASE_URL;
use crate::recent_projects::{current_unix_secs, format_last_opened, normalize_project_key};
use crate::ui::icons::{EditorIcon, draw_icon};
use crate::ui::theme;
use crate::ui::{EditorAction, EditorUiState, HubTab};

/// Draws the full-window compact Project Hub when `ui_state.show_project_hub` is true.
pub fn draw_project_hub(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    active_project: &Project,
    info: EngineInfo,
) {
    // Compact Left Navigation Rail (208 px, #252526)
    egui::SidePanel::left("rustforge_hub_rail")
        .resizable(false)
        .exact_width(208.0)
        .frame(
            egui::Frame::side_top_panel(&ctx.style())
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .inner_margin(Margin::same(theme::SPACE_MD as i8)),
        )
        .show(ctx, |ui| {
            // Minimal brand header (no decorative card glow)
            ui.label(
                RichText::new("RUSTFORGE")
                    .color(theme::TEXT_BRIGHT)
                    .strong()
                    .size(theme::FONT_HEADING),
            );
            ui.label(
                RichText::new(format!("{} {}", info.name, theme::DISPLAY_VERSION))
                    .color(theme::TEXT_MUTED)
                    .small(),
            );

            ui.add_space(theme::SPACE_MD);
            ui.separator();
            ui.add_space(theme::SPACE_SM);

            hub_nav_button(
                ui,
                EditorIcon::Folder,
                &format!("Projects ({})", ui_state.discovered_projects.len()),
                ui_state.hub_tab == HubTab::Projects,
                false,
                || {
                    ui_state.hub_tab = HubTab::Projects;
                    ui_state.refresh_discovered_projects();
                },
            );
            ui.add_space(theme::SPACE_XS);

            hub_nav_button(
                ui,
                EditorIcon::Cube3D,
                "New Project",
                ui_state.hub_tab == HubTab::Templates,
                false,
                || {
                    ui_state.hub_tab = HubTab::Templates;
                    ui_state.project_status = None;
                },
            );
            ui.add_space(theme::SPACE_XS);

            let packs_ready = ui_state.starter_packs.is_ready();
            let installed_n = ui_state.starter_packs.installed_pack_count();
            let total_n = ui_state.starter_packs.packs.len();
            let installs_label = if packs_ready {
                format!("Starter Assets ({installed_n}/{total_n})")
            } else {
                format!("Starter Assets ({installed_n}/{total_n}) !")
            };
            hub_nav_button(
                ui,
                EditorIcon::Shader,
                &installs_label,
                ui_state.hub_tab == HubTab::Installs,
                !packs_ready,
                || {
                    ui_state.hub_tab = HubTab::Installs;
                },
            );

            ui.add_space(theme::SPACE_MD);
            ui.separator();
            ui.add_space(theme::SPACE_SM);

            ui.label(
                RichText::new("ACTIVE SESSION")
                    .color(theme::TEXT_MUTED)
                    .small()
                    .strong(),
            );
            ui.add_space(theme::SPACE_XS);
            ui.label(
                RichText::new(&active_project.manifest.name)
                    .color(theme::TEXT_BRIGHT)
                    .strong(),
            );
            ui.label(
                RichText::new(format!(
                    "{}  |  {} scene(s)",
                    active_project.manifest.settings.default_workspace,
                    active_project.manifest.scenes.len()
                ))
                .color(theme::TEXT_MUTED)
                .small(),
            );
            ui.add_space(theme::SPACE_SM);

            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Resume Editor").color(theme::TEXT_ON_ACCENT),
                    )
                    .min_size(Vec2::new(ui.available_width(), theme::ROW_HEIGHT))
                    .fill(theme::ACCENT_BLUE),
                )
                .clicked()
            {
                ui_state.show_project_hub = false;
            }

            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                ui.label(
                    RichText::new(theme::DISPLAY_VERSION)
                        .color(theme::TEXT_DIM)
                        .small(),
                );
            });
        });

    // Main Hub Surface (#1E1E1E)
    egui::CentralPanel::default()
        .frame(
            egui::Frame::central_panel(&ctx.style())
                .fill(theme::BG_BASE)
                .inner_margin(Margin::same(theme::SPACE_LG as i8)),
        )
        .show(ctx, |ui| {
            // Prerequisite Starter Assets Warning Banner
            if !ui_state.starter_packs.is_ready() || ui_state.pack_download.in_progress {
                draw_starter_assets_warning_banner(ui, ui_state);
                ui.add_space(theme::SPACE_SM);
            } else if let Some(ok_msg) = &ui_state.pack_download.last_success {
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, theme::ACCENT_GREEN))
                    .corner_radius(CornerRadius::same(theme::RADIUS_MD))
                    .inner_margin(Margin::symmetric(theme::SPACE_SM as i8, theme::SPACE_XS as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            draw_icon(ui, EditorIcon::Info, 13.0, theme::ACCENT_GREEN);
                            ui.colored_label(theme::ACCENT_GREEN, ok_msg);
                        });
                    });
                ui.add_space(theme::SPACE_SM);
            }

            if let Some((ok, msg)) = &ui_state.project_status {
                let col = if *ok {
                    theme::ACCENT_GREEN
                } else {
                    theme::ACCENT_RED
                };
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, col))
                    .corner_radius(CornerRadius::same(theme::RADIUS_MD))
                    .inner_margin(Margin::symmetric(theme::SPACE_SM as i8, theme::SPACE_XS as i8))
                    .show(ui, |ui| {
                        ui.colored_label(col, msg);
                    });
                ui.add_space(theme::SPACE_SM);
            }

            match ui_state.hub_tab {
                HubTab::Projects => draw_projects_list_tab(ui, ui_state, active_project),
                HubTab::Templates => draw_template_gallery_tab(ui, ui_state),
                HubTab::Installs => draw_starter_assets_tab(ui, ui_state),
            }
        });

    // Safe Confirmation Modal before deleting any project
    draw_delete_project_confirm_modal(ctx, ui_state);
}

fn hub_nav_button(
    ui: &mut egui::Ui,
    icon: EditorIcon,
    label: &str,
    active: bool,
    warn: bool,
    on_click: impl FnOnce(),
) {
    let fill = if active {
        theme::ACCENT_BLUE
    } else {
        Color32::TRANSPARENT
    };
    let text_col = if active {
        theme::TEXT_ON_ACCENT
    } else if warn {
        theme::ACCENT_AMBER
    } else {
        theme::TEXT_PRIMARY
    };

    let resp = egui::Frame::NONE
        .fill(fill)
        .corner_radius(CornerRadius::same(theme::RADIUS_MD))
        .inner_margin(Margin::symmetric(theme::SPACE_SM as i8, theme::SPACE_XS as i8))
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 4.0).max(120.0));
            ui.set_min_height(theme::ROW_HEIGHT_COMPACT - 4.0);
            ui.horizontal(|ui| {
                draw_icon(ui, icon, 13.0, text_col);
                ui.label(RichText::new(label).color(text_col));
            });
        })
        .response
        .interact(Sense::click());
    if resp.clicked() {
        on_click();
    }
}

fn draw_projects_list_tab(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    active_project: &Project,
) {
    // Compact top toolbar row
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Projects")
                .size(theme::FONT_HEADING)
                .color(theme::TEXT_BRIGHT)
                .strong(),
        );
        ui.add_space(theme::SPACE_SM);
        ui.add(
            egui::TextEdit::singleline(&mut ui_state.hub_search)
                .hint_text("Search projects...")
                .desired_width(240.0),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("+ New Project").color(theme::TEXT_ON_ACCENT),
                    )
                    .min_size(Vec2::new(108.0, theme::ROW_HEIGHT))
                    .fill(theme::ACCENT_BLUE),
                )
                .clicked()
            {
                ui_state.hub_tab = HubTab::Templates;
                ui_state.project_status = None;
            }
            if ui
                .add(
                    egui::Button::new("Refresh")
                        .min_size(Vec2::new(68.0, theme::ROW_HEIGHT)),
                )
                .clicked()
            {
                ui_state.refresh_discovered_projects();
            }
        });
    });

    ui.add_space(theme::SPACE_SM);

    let filter = ui_state.hub_search.trim().to_ascii_lowercase();
    let projects = ui_state.discovered_projects.clone();
    let active_key = normalize_project_key(&active_project.root_dir);
    let now_secs = current_unix_secs();

    // Dense Tool Table Container (#252526 + #3F3F46 border, max 3 px radius)
    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(theme::RADIUS_MD))
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            // Table Header Row (24 px)
            egui::Frame::NONE
                .fill(theme::BG_BASE)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .inner_margin(Margin::symmetric(theme::SPACE_SM as i8, theme::SPACE_XS as i8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [220.0, theme::ROW_HEIGHT_COMPACT],
                            egui::Label::new(
                                RichText::new("Project").color(theme::TEXT_MUTED).small().strong(),
                            ),
                        );
                        ui.add_sized(
                            [56.0, theme::ROW_HEIGHT_COMPACT],
                            egui::Label::new(
                                RichText::new("Mode").color(theme::TEXT_MUTED).small().strong(),
                            ),
                        );
                        ui.add_sized(
                            [64.0, theme::ROW_HEIGHT_COMPACT],
                            egui::Label::new(
                                RichText::new("Scenes").color(theme::TEXT_MUTED).small().strong(),
                            ),
                        );
                        ui.add_sized(
                            [104.0, theme::ROW_HEIGHT_COMPACT],
                            egui::Label::new(
                                RichText::new("Last Opened")
                                    .color(theme::TEXT_MUTED)
                                    .small()
                                    .strong(),
                            ),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new("Actions")
                                    .color(theme::TEXT_MUTED)
                                    .small()
                                    .strong(),
                            );
                        });
                    });
                });

            egui::ScrollArea::vertical()
                .id_salt("hub_compact_projects_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if projects.is_empty() {
                        egui::Frame::NONE
                            .inner_margin(Margin::same(theme::SPACE_LG as i8))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(
                                        "No projects in `projects/`. Click '+ New Project' to create one.",
                                    )
                                    .color(theme::TEXT_MUTED),
                                );
                            });
                        return;
                    }

                    for (idx, proj) in projects.iter().enumerate() {
                        if !filter.is_empty()
                            && !proj.name.to_ascii_lowercase().contains(&filter)
                            && !proj
                                .root_dir
                                .to_string_lossy()
                                .to_ascii_lowercase()
                                .contains(&filter)
                        {
                            continue;
                        }

                        let proj_key = normalize_project_key(&proj.root_dir);
                        let is_active = proj_key == active_key;
                        let last_opened = format_last_opened(
                            ui_state.recent_projects.timestamp_for(&proj.root_dir),
                            now_secs,
                        );
                        let row_bg = if is_active {
                            theme::BG_ACTIVE_LINE
                        } else if idx % 2 == 1 {
                            theme::BG_BASE
                        } else {
                            theme::BG_PANEL
                        };

                        let row_resp = egui::Frame::NONE
                            .fill(row_bg)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_ACTIVE_LINE))
                            .inner_margin(Margin::symmetric(
                                theme::SPACE_SM as i8,
                                theme::SPACE_XS as i8,
                            ))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    // Name + folder tooltip (compact 24 px row)
                                    let name_col = if is_active {
                                        theme::TEXT_BRIGHT
                                    } else {
                                        theme::TEXT_PRIMARY
                                    };
                                    let name_text = if is_active {
                                        format!("{}  (Active)", proj.name)
                                    } else {
                                        proj.name.clone()
                                    };
                                    ui.add_sized(
                                        [220.0, theme::ROW_HEIGHT],
                                        egui::Label::new(RichText::new(name_text).color(name_col))
                                            .truncate(),
                                    )
                                    .on_hover_text(proj.root_dir.display().to_string());

                                    let mode_str = match proj.default_workspace {
                                        WorkspaceMode::Mode2D => "2D",
                                        WorkspaceMode::Mode3D => "3D",
                                    };
                                    ui.add_sized(
                                        [56.0, theme::ROW_HEIGHT],
                                        egui::Label::new(
                                            RichText::new(mode_str)
                                                .monospace()
                                                .color(theme::TEXT_MUTED),
                                        ),
                                    );

                                    ui.add_sized(
                                        [64.0, theme::ROW_HEIGHT],
                                        egui::Label::new(
                                            RichText::new(proj.scene_count.to_string())
                                                .monospace()
                                                .color(theme::TEXT_MUTED),
                                        ),
                                    );

                                    ui.add_sized(
                                        [104.0, theme::ROW_HEIGHT],
                                        egui::Label::new(
                                            RichText::new(last_opened)
                                                .color(theme::TEXT_MUTED)
                                                .small(),
                                        ),
                                    );

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Delete")
                                                            .color(theme::ACCENT_RED),
                                                    )
                                                    .min_size(Vec2::new(
                                                        56.0,
                                                        theme::ROW_HEIGHT_COMPACT,
                                                    ))
                                                    .fill(theme::BG_CONTROL),
                                                )
                                                .on_hover_text("Delete project permanently")
                                                .clicked()
                                            {
                                                ui_state.pending_delete_project = Some((
                                                    proj.name.clone(),
                                                    proj.root_dir.clone(),
                                                ));
                                            }

                                            if ui
                                                .add(
                                                    egui::Button::new("Folder").min_size(
                                                        Vec2::new(52.0, theme::ROW_HEIGHT_COMPACT),
                                                    ),
                                                )
                                                .on_hover_text("Open folder in File Explorer")
                                                .clicked()
                                            {
                                                ui_state.push_action(
                                                    EditorAction::OpenFolderInExplorer(
                                                        proj.root_dir.clone(),
                                                    ),
                                                );
                                            }

                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("Open")
                                                            .color(theme::TEXT_ON_ACCENT),
                                                    )
                                                    .min_size(Vec2::new(
                                                        56.0,
                                                        theme::ROW_HEIGHT_COMPACT,
                                                    ))
                                                    .fill(theme::ACCENT_BLUE),
                                                )
                                                .clicked()
                                            {
                                                ui_state.show_project_hub = false;
                                                ui_state.push_action(EditorAction::OpenProjectDir(
                                                    proj.root_dir.clone(),
                                                ));
                                            }
                                        },
                                    );
                                });
                            })
                            .response
                            .interact(Sense::click());

                        if row_resp.double_clicked() {
                            ui_state.show_project_hub = false;
                            ui_state.push_action(EditorAction::OpenProjectDir(
                                proj.root_dir.clone(),
                            ));
                        }
                    }
                });
        });
}

fn draw_template_gallery_tab(ui: &mut egui::Ui, ui_state: &mut EditorUiState) {
    ui.label(
        RichText::new("New Project")
            .size(theme::FONT_HEADING)
            .color(theme::TEXT_BRIGHT)
            .strong(),
    );
    ui.label(
        RichText::new("Select a starter template (includes scene + ForgeScript `.rf` behavior).")
            .color(theme::TEXT_MUTED)
            .small(),
    );
    ui.add_space(theme::SPACE_SM);

    // Compact selectable template rows (tool list style, max 3 px radius)
    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(theme::RADIUS_MD))
        .inner_margin(Margin::same(theme::SPACE_XS as i8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("hub_templates_scroll")
                .max_height((ui.available_height() - 156.0).max(150.0))
                .show(ui, |ui| {
                    for tpl in ProjectTemplate::ALL {
                        let selected = ui_state.selected_template == tpl;
                        let fill = if selected {
                            theme::ACCENT_BLUE
                        } else {
                            Color32::TRANSPARENT
                        };
                        let title_col = if selected {
                            theme::TEXT_ON_ACCENT
                        } else {
                            theme::TEXT_PRIMARY
                        };
                        let desc_col = if selected {
                            theme::TEXT_BRIGHT
                        } else {
                            theme::TEXT_MUTED
                        };

                        let resp = egui::Frame::NONE
                            .fill(fill)
                            .corner_radius(CornerRadius::same(theme::RADIUS_SM))
                            .inner_margin(Margin::symmetric(
                                theme::SPACE_SM as i8,
                                theme::SPACE_XS as i8,
                            ))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [44.0, theme::ROW_HEIGHT_COMPACT],
                                        egui::Label::new(
                                            RichText::new(tpl.badge())
                                                .monospace()
                                                .strong()
                                                .color(title_col),
                                        ),
                                    );
                                    ui.add_sized(
                                        [170.0, theme::ROW_HEIGHT_COMPACT],
                                        egui::Label::new(
                                            RichText::new(tpl.title()).strong().color(title_col),
                                        ),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(tpl.description())
                                                .color(desc_col)
                                                .small(),
                                        )
                                        .truncate(),
                                    );
                                });
                            })
                            .response
                            .interact(Sense::click());
                        if resp.clicked() {
                            ui_state.selected_template = tpl;
                        }
                    }
                });
        });

    ui.add_space(theme::SPACE_SM);

    // Compact Project Configuration Form
    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(theme::RADIUS_MD))
        .inner_margin(Margin::same(theme::SPACE_MD as i8))
        .show(ui, |ui| {
            egui::Grid::new("hub_create_project_form")
                .num_columns(2)
                .spacing([theme::SPACE_MD, theme::SPACE_SM])
                .show(ui, |ui| {
                    ui.label("Project Name");
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.new_project_name)
                            .hint_text("My Game")
                            .desired_width(280.0),
                    );
                    ui.end_row();

                    ui.label("Author");
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.new_project_author)
                            .hint_text("RustForge Developer")
                            .desired_width(280.0),
                    );
                    ui.end_row();
                });

            ui.add_space(theme::SPACE_SM);

            let packs_ready = ui_state.starter_packs.is_ready();
            if !packs_ready {
                ui.horizontal(|ui| {
                    draw_icon(ui, EditorIcon::Warn, 13.0, theme::ACCENT_AMBER);
                    ui.colored_label(
                        theme::ACCENT_AMBER,
                        "Unduh Starter Assets terlebih dahulu sebelum membuat project baru.",
                    );
                });
                ui.add_space(theme::SPACE_XS);
            }

            let can_create = packs_ready && !ui_state.new_project_name.trim().is_empty();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        can_create,
                        egui::Button::new(
                            RichText::new(format!(
                                "Create {} Project",
                                ui_state.selected_template.badge()
                            ))
                            .color(if can_create {
                                theme::TEXT_ON_ACCENT
                            } else {
                                theme::TEXT_MUTED
                            }),
                        )
                        .min_size(Vec2::new(152.0, theme::ROW_HEIGHT))
                        .fill(if can_create {
                            theme::ACCENT_BLUE
                        } else {
                            theme::BG_CONTROL
                        }),
                    )
                    .clicked()
                {
                    ui_state.push_action(EditorAction::CreateProjectFromTemplate {
                        name: ui_state.new_project_name.trim().to_owned(),
                        author: ui_state.new_project_author.trim().to_owned(),
                        template: ui_state.selected_template,
                    });
                }

                if ui
                    .add(
                        egui::Button::new("Cancel")
                            .min_size(Vec2::new(72.0, theme::ROW_HEIGHT)),
                    )
                    .clicked()
                {
                    ui_state.hub_tab = HubTab::Projects;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("Selected: {}", ui_state.selected_template.title()))
                            .color(theme::TEXT_MUTED)
                            .small(),
                    );
                });
            });
        });
}

fn draw_delete_project_confirm_modal(ctx: &egui::Context, ui_state: &mut EditorUiState) {
    let Some((proj_name, proj_dir)) = ui_state.pending_delete_project.clone() else {
        return;
    };

    let mut open = true;
    let mut clear_pending = false;
    egui::Window::new("Confirm Delete Project")
        .collapsible(false)
        .resizable(false)
        .default_width(380.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!("Delete project '{proj_name}' permanently?"))
                    .color(theme::TEXT_BRIGHT)
                    .strong(),
            );
            ui.add_space(theme::SPACE_XS);
            ui.label(
                RichText::new(format!("Path: {}", proj_dir.display()))
                    .monospace()
                    .color(theme::TEXT_MUTED)
                    .small(),
            );
            ui.label(
                RichText::new("All scenes, scripts, and assets inside this folder will be removed.")
                    .color(theme::ACCENT_AMBER)
                    .small(),
            );
            ui.add_space(theme::SPACE_MD);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Delete Permanently").color(theme::TEXT_ON_ACCENT),
                        )
                        .min_size(Vec2::new(132.0, theme::ROW_HEIGHT))
                        .fill(theme::BTN_DANGER),
                    )
                    .clicked()
                {
                    ui_state.push_action(EditorAction::DeleteProjectDir(proj_dir));
                    clear_pending = true;
                }
                if ui
                    .add(
                        egui::Button::new("Cancel")
                            .min_size(Vec2::new(72.0, theme::ROW_HEIGHT)),
                    )
                    .clicked()
                {
                    clear_pending = true;
                }
            });
        });

    if !open || clear_pending {
        ui_state.pending_delete_project = None;
    }
}

fn draw_starter_assets_warning_banner(ui: &mut egui::Ui, ui_state: &mut EditorUiState) {
    let downloading = ui_state.pack_download.in_progress;
    let border_col = if ui_state.pack_download.last_error.is_some() {
        theme::ACCENT_RED
    } else if downloading {
        theme::ACCENT_BLUE
    } else {
        theme::ACCENT_AMBER
    };

    egui::Frame::NONE
        .fill(theme::BG_WARN_BANNER)
        .stroke(Stroke::new(1.0_f32, border_col))
        .corner_radius(CornerRadius::same(theme::RADIUS_MD))
        .inner_margin(Margin::symmetric(theme::SPACE_MD as i8, theme::SPACE_SM as i8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                draw_icon(ui, EditorIcon::Warn, 14.0, border_col);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Starter Assets Diperlukan Sebelum Membuat Project")
                            .strong()
                            .color(theme::TEXT_BRIGHT),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Unduh paket aset inti RustForge ({}/{} terpasang) dari GitHub agar template, shader, dan audio siap digunakan.",
                            ui_state.starter_packs.installed_pack_count(),
                            ui_state.starter_packs.packs.len()
                        ))
                        .color(theme::TEXT_MUTED)
                        .small(),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let btn_label = if downloading {
                        "Mengunduh..."
                    } else if ui_state.pack_download.last_error.is_some() {
                        "Coba Unduh Ulang"
                    } else {
                        "Unduh Starter Assets"
                    };
                    if ui
                        .add_enabled(
                            !downloading,
                            egui::Button::new(
                                RichText::new(btn_label).color(theme::TEXT_ON_ACCENT),
                            )
                            .min_size(Vec2::new(140.0, theme::ROW_HEIGHT))
                            .fill(theme::ACCENT_BLUE),
                        )
                        .clicked()
                    {
                        ui_state.push_action(EditorAction::DownloadStarterPacks);
                    }
                    if ui_state.hub_tab != HubTab::Installs
                        && ui
                            .add(
                                egui::Button::new("Lihat Paket")
                                    .min_size(Vec2::new(80.0, theme::ROW_HEIGHT)),
                            )
                            .clicked()
                    {
                        ui_state.hub_tab = HubTab::Installs;
                    }
                });
            });

            if downloading {
                ui.add_space(theme::SPACE_XS);
                let total = ui_state.pack_download.total_files.max(1);
                let done = ui_state.pack_download.completed_files.min(total);
                let frac = done as f32 / total as f32;
                let kb = ui_state.pack_download.bytes_downloaded as f64 / 1024.0;
                ui.add(
                    egui::ProgressBar::new(frac)
                        .text(format!(
                            "{done}/{total} file ({kb:.1} KB) — {}",
                            ui_state.pack_download.current_file
                        ))
                        .desired_height(18.0),
                );
            }

            if let Some(err) = &ui_state.pack_download.last_error {
                ui.add_space(theme::SPACE_XS);
                ui.colored_label(theme::ACCENT_RED, err);
            }
        });
}

fn draw_starter_assets_tab(ui: &mut egui::Ui, ui_state: &mut EditorUiState) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Starter Assets")
                    .size(theme::FONT_HEADING)
                    .color(theme::TEXT_BRIGHT)
                    .strong(),
            );
            ui.label(
                RichText::new(format!("Source: {OFFICIAL_ASSETS_BASE_URL}"))
                    .color(theme::TEXT_MUTED)
                    .monospace()
                    .small(),
            );
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let downloading = ui_state.pack_download.in_progress;
            let label = if downloading {
                "Mengunduh..."
            } else if ui_state.starter_packs.is_ready() {
                "Unduh Ulang Semua"
            } else {
                "Unduh Semua Paket"
            };
            if ui
                .add_enabled(
                    !downloading,
                    egui::Button::new(RichText::new(label).color(theme::TEXT_ON_ACCENT))
                        .min_size(Vec2::new(136.0, theme::ROW_HEIGHT))
                        .fill(theme::ACCENT_BLUE),
                )
                .clicked()
            {
                ui_state.push_action(EditorAction::DownloadStarterPacks);
            }
            if ui_state.starter_packs.manifest_present
                && ui
                    .add_enabled(
                        !downloading,
                        egui::Button::new("Reset Status")
                            .min_size(Vec2::new(88.0, theme::ROW_HEIGHT)),
                    )
                    .on_hover_text("Hapus manifest status agar bisa menguji unduhan ulang")
                    .clicked()
            {
                ui_state.push_action(EditorAction::ResetStarterPacks);
            }
        });
    });

    ui.add_space(theme::SPACE_SM);

    egui::Frame::NONE
        .fill(theme::BG_PANEL)
        .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(theme::RADIUS_MD))
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("hub_starter_packs_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (idx, pack) in ui_state.starter_packs.packs.iter().enumerate() {
                        let status_col = if pack.installed {
                            theme::ACCENT_GREEN
                        } else {
                            theme::ACCENT_AMBER
                        };
                        let row_bg = if idx % 2 == 1 {
                            theme::BG_BASE
                        } else {
                            theme::BG_PANEL
                        };
                        egui::Frame::NONE
                            .fill(row_bg)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_ACTIVE_LINE))
                            .inner_margin(Margin::symmetric(
                                theme::SPACE_MD as i8,
                                theme::SPACE_SM as i8,
                            ))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(
                                            RichText::new(pack.name)
                                                .color(theme::TEXT_BRIGHT)
                                                .strong(),
                                        );
                                        ui.label(
                                            RichText::new(format!(
                                                "{}  |  {}/{} files ({:.1} KB)",
                                                pack.description,
                                                pack.present_files,
                                                pack.total_files,
                                                pack.bytes_on_disk as f64 / 1024.0
                                            ))
                                            .color(theme::TEXT_MUTED)
                                            .small(),
                                        );
                                    });
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let badge = if pack.installed {
                                                "INSTALLED"
                                            } else {
                                                "REQUIRED"
                                            };
                                            ui.colored_label(
                                                status_col,
                                                RichText::new(badge).monospace().strong().small(),
                                            );
                                        },
                                    );
                                });
                            });
                    }
                });
        });
}
