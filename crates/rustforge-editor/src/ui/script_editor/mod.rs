//! Fullscreen VS Code-style native `egui` Script Editor workspace (Fase 3):
//! - Hides Hierarchy & Inspector for maximum coding canvas
//! - Left thin Activity Bar + collapsible Project File Explorer / Search / API Reference
//! - Center multi-file tabs (with dirty markers & close), Breadcrumb, Find/Replace (`Ctrl+F`/`Ctrl+H`),
//!   VS Code code editor (line numbers, active-line highlight, indent guides, red squiggles,
//!   auto-indent, auto-close pairs, undo/redo, `Ctrl+/`, real parser-backed autocomplete, & Minimap)
//! - Bottom panel with `Problems`, `Output`, and `Console`
//! - Floating `Ctrl+P` Quick Open file picker (NEVER triggers Play in Script mode)

pub mod bottom_panel;
pub mod code_area;
pub mod editing;
pub mod highlight;
pub mod state;

use std::path::Path;

use egui::{Color32, CornerRadius, Margin, RichText, Sense, Stroke, Vec2};
use rustforge_project::Project;
use rustforge_script::{BUILTIN_FUNCTIONS, SELF_PROPERTIES, ScriptPreset, analyze_script};

pub use state::{OpenScriptTab, ScriptActivityTab, ScriptBottomTab, ScriptEditorState};

use crate::ui::icons::{EditorIcon, paint_icon_in_rect};
use crate::ui::{EditorAction, EditorUiState, theme};
use editing::{
    char_index_to_line_col, find_all_matches, replace_all_matches, replace_char_range,
};

const BG_ACTIVITY: Color32 = theme::BG_PANEL;
const BG_SIDEBAR: Color32 = theme::BG_PANEL;
const BG_TABBAR: Color32 = theme::BG_PANEL;
const BG_EDITOR: Color32 = theme::BG_BASE;
const BG_INPUT: Color32 = theme::BG_CONTROL;
const BORDER_SUBTLE: Color32 = theme::BORDER_SUBTLE;
const TEXT_PRIMARY: Color32 = theme::TEXT_PRIMARY;
const TEXT_MUTED: Color32 = theme::TEXT_MUTED;
const ACCENT_BLUE: Color32 = theme::ACCENT_BLUE;

/// Draws the fullscreen VS Code-style Script Editor workspace when `ui_state.script_editor_active` is true.
pub fn draw_script_editor_panel(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    project: &Project,
) {
    // Ensure at least the active legacy script is mirrored into multi-file tabs
    if ui_state.script_workspace.tabs.is_empty() {
        if let Some(rel) = ui_state.active_script_path.clone() {
            let src = ui_state.script_editor_buffer.clone();
            ui_state.script_workspace.open_or_focus_tab(&rel, src);
        } else if let Some(first) = project.list_script_files().into_iter().next() {
            if let Ok(src) = project.load_script(&first) {
                ui_state.script_workspace.open_or_focus_tab(&first, src);
            }
        }
    }

    // Consume one-shot jump-to-line requests (e.g. clicking an error line in Console)
    if let Some(target_line) = ui_state.script_jump_to_line.take() {
        ui_state.script_workspace.jump_active_to(target_line, 1);
    }

    // Handle Script-workspace keyboard shortcuts (`Ctrl+S`, `Ctrl+F`, `Ctrl+H`, `Ctrl+P`, `Ctrl+B`, `Ctrl+J`, `Esc`)
    handle_script_workspace_shortcuts(ctx, ui_state);

    // Run real ForgeScript parser & static analyzer on the active tab (if `.rf`)
    let active_analysis = ui_state
        .script_workspace
        .active_tab()
        .filter(|t| t.is_forgescript())
        .map(|t| analyze_script(&t.buffer))
        .unwrap_or_default();

    // Sync status bar & legacy window title telemetry
    let tab_snapshot = ui_state.script_workspace.active_tab().map(|tab| {
        (
            tab.rel_path.clone(),
            tab.dirty,
            tab.cursor_line,
            tab.cursor_col,
            tab.is_forgescript(),
        )
    });
    if let Some((rel, dirty, line, col, is_rf)) = tab_snapshot {
        ui_state.active_script_path = Some(rel);
        ui_state.script_editor_dirty = dirty;
        ui_state.script_workspace.status_line = line;
        ui_state.script_workspace.status_col = col;
        ui_state.script_workspace.status_is_forgescript = is_rf;
        ui_state.script_workspace.status_errors = active_analysis.error_count();
        ui_state.script_workspace.status_warnings = active_analysis.warning_count();
        ui_state.script_workspace.status_exports = active_analysis.exports.len();
        ui_state.script_workspace.status_functions = active_analysis.functions.len();
    } else {
        ui_state.active_script_path = None;
        ui_state.script_editor_dirty = false;
        ui_state.script_workspace.status_is_forgescript = false;
        ui_state.script_workspace.status_errors = 0;
        ui_state.script_workspace.status_warnings = 0;
    }

    if ui_state.script_workspace.cached_project_root.as_deref() != Some(project.root_dir.as_path())
    {
        ui_state.script_workspace.cached_project_files = collect_project_text_files(project);
        ui_state.script_workspace.cached_project_root = Some(project.root_dir.clone());
    }
    let project_files = ui_state.script_workspace.cached_project_files.clone();

    egui::CentralPanel::default()
        .frame(
            egui::Frame::central_panel(&ctx.style())
                .fill(BG_EDITOR)
                .inner_margin(Margin::same(0)),
        )
        .show(ctx, |ui| {
            // 1. Thin VS Code Left Activity Bar (40px)
            egui::SidePanel::left("script_activity_bar")
                .resizable(false)
                .exact_width(40.0)
                .frame(
                    egui::Frame::NONE
                        .fill(BG_ACTIVITY)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .inner_margin(Margin::symmetric(4, 6)),
                )
                .show_inside(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        activity_btn(
                            ui,
                            EditorIcon::Folder,
                            "Explorer (Ctrl+B)",
                            ui_state.script_workspace.sidebar_open
                                && ui_state.script_workspace.activity_tab
                                    == ScriptActivityTab::Explorer,
                            || {
                                if ui_state.script_workspace.sidebar_open
                                    && ui_state.script_workspace.activity_tab
                                        == ScriptActivityTab::Explorer
                                {
                                    ui_state.script_workspace.sidebar_open = false;
                                } else {
                                    ui_state.script_workspace.sidebar_open = true;
                                    ui_state.script_workspace.activity_tab =
                                        ScriptActivityTab::Explorer;
                                }
                            },
                        );
                        ui.add_space(6.0);
                        activity_btn(
                            ui,
                            EditorIcon::Search,
                            "Find & Replace (Ctrl+F)",
                            ui_state.script_workspace.sidebar_open
                                && ui_state.script_workspace.activity_tab
                                    == ScriptActivityTab::Search,
                            || {
                                if ui_state.script_workspace.sidebar_open
                                    && ui_state.script_workspace.activity_tab
                                        == ScriptActivityTab::Search
                                {
                                    ui_state.script_workspace.sidebar_open = false;
                                } else {
                                    ui_state.script_workspace.sidebar_open = true;
                                    ui_state.script_workspace.activity_tab =
                                        ScriptActivityTab::Search;
                                }
                            },
                        );
                        ui.add_space(6.0);
                        activity_btn(
                            ui,
                            EditorIcon::Script,
                            "ForgeScript API Reference",
                            ui_state.script_workspace.sidebar_open
                                && ui_state.script_workspace.activity_tab
                                    == ScriptActivityTab::ApiDocs,
                            || {
                                if ui_state.script_workspace.sidebar_open
                                    && ui_state.script_workspace.activity_tab
                                        == ScriptActivityTab::ApiDocs
                                {
                                    ui_state.script_workspace.sidebar_open = false;
                                } else {
                                    ui_state.script_workspace.sidebar_open = true;
                                    ui_state.script_workspace.activity_tab =
                                        ScriptActivityTab::ApiDocs;
                                }
                            },
                        );

                        ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                            ui.add_space(4.0);
                            activity_btn(
                                ui,
                                EditorIcon::Terminal,
                                "Toggle Bottom Panel (Ctrl+J)",
                                ui_state.script_workspace.bottom_panel_open,
                                || {
                                    ui_state.script_workspace.bottom_panel_open =
                                        !ui_state.script_workspace.bottom_panel_open;
                                },
                            );
                        });
                    });
                });

            // 2. Collapsible Left Sidebar (Project File Explorer / Search / API Docs)
            if ui_state.script_workspace.sidebar_open {
                egui::SidePanel::left("script_left_sidebar")
                    .resizable(true)
                    .default_width(228.0)
                    .width_range(180.0..=340.0)
                    .frame(
                        egui::Frame::NONE
                            .fill(BG_SIDEBAR)
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .inner_margin(Margin::symmetric(8, 8)),
                    )
                    .show_inside(ui, |ui| match ui_state.script_workspace.activity_tab {
                        ScriptActivityTab::Explorer => {
                            draw_explorer_sidebar(ui, ui_state, project, &project_files);
                        }
                        ScriptActivityTab::Search => {
                            draw_search_sidebar(ui, ui_state);
                        }
                        ScriptActivityTab::ApiDocs => {
                            draw_api_docs_sidebar(ui);
                        }
                    });
            }

            // 3. Bottom Problems / Output / Console Panel
            bottom_panel::draw_script_bottom_panel(ui, ui_state, &active_analysis);

            // 4. Center Editor Column: Tab Bar + Breadcrumb + Find/Replace + Code Area + Minimap
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(BG_EDITOR).inner_margin(Margin::same(0)))
                .show_inside(ui, |ui| {
                    // 4a. Multi-File Tab Bar
                    draw_tab_bar(ui, ui_state);

                    // 4b. Breadcrumb Bar (`Project > folder > file > fn name`)
                    draw_breadcrumb_bar(ui, ui_state, project, &active_analysis);

                    // 4c. Inline Find (`Ctrl+F`) & Replace (`Ctrl+H`) Bar
                    if ui_state.script_workspace.find_open {
                        draw_find_replace_bar(ui, ui_state);
                    }

                    // 4d. Main Code Surface + Minimap (or clean Empty State)
                    if ui_state.script_workspace.tabs.is_empty() {
                        ui.centered_and_justified(|ui| {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("No file open")
                                        .color(TEXT_PRIMARY)
                                        .size(16.0)
                                        .strong(),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(
                                        "Select a file in the Explorer or press Ctrl+P to Quick Open.",
                                    )
                                    .color(TEXT_MUTED),
                                );
                            });
                        });
                    } else {
                        code_area::draw_code_area(
                            ctx,
                            ui,
                            &mut ui_state.script_workspace,
                            &active_analysis,
                        );
                    }
                });
        });

    // 5. Floating `Ctrl+P` Quick Open File Picker Palette
    if ui_state.script_workspace.quick_open_visible {
        draw_quick_open_palette(ctx, ui_state, project, &project_files);
    }
}

fn handle_script_workspace_shortcuts(ctx: &egui::Context, ui_state: &mut EditorUiState) {
    // Ctrl+S: Save active tab
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::S)) {
        save_active_tab(ui_state);
    }

    // Ctrl+P: Open Quick Open palette (NEVER triggers Play in Script workspace!)
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::P)) {
        ui_state.script_workspace.quick_open_visible = true;
        ui_state.script_workspace.quick_open_query.clear();
        ui_state.script_workspace.quick_open_selected = 0;
        ui_state.script_workspace.quick_open_focus_requested = true;
        ui_state.script_workspace.autocomplete_open = false;
    }

    // Ctrl+F: Open inline Find bar
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::F)) {
        ui_state.script_workspace.find_open = true;
        ui_state.script_workspace.find_focus_requested = true;
        ui_state.script_workspace.autocomplete_open = false;
    }

    // Ctrl+H: Open inline Find & Replace bar
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::H)) {
        ui_state.script_workspace.find_open = true;
        ui_state.script_workspace.replace_open = true;
        ui_state.script_workspace.find_focus_requested = true;
        ui_state.script_workspace.autocomplete_open = false;
    }

    // Ctrl+B: Toggle left sidebar
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::B)) {
        ui_state.script_workspace.sidebar_open = !ui_state.script_workspace.sidebar_open;
    }

    // Ctrl+J: Toggle bottom Problems/Output/Console panel
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::J)) {
        ui_state.script_workspace.bottom_panel_open = !ui_state.script_workspace.bottom_panel_open;
    }

    // Esc: Dismiss Quick Open, Autocomplete, or Find bar cleanly (never closes app)
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        if ui_state.script_workspace.quick_open_visible {
            ui_state.script_workspace.quick_open_visible = false;
        } else if ui_state.script_workspace.autocomplete_open {
            ui_state.script_workspace.autocomplete_open = false;
            if let Some(tab) = ui_state.script_workspace.active_tab() {
                ui_state.script_workspace.autocomplete_dismissed_at = Some(tab.cursor_char);
            }
        } else if ui_state.script_workspace.find_open {
            ui_state.script_workspace.find_open = false;
            ui_state.script_workspace.replace_open = false;
        }
    }
}

fn save_active_tab(ui_state: &mut EditorUiState) {
    if let Some(tab) = ui_state.script_workspace.active_tab() {
        ui_state.push_action(EditorAction::SaveScriptFile {
            rel_path: tab.rel_path.clone(),
            source: tab.buffer.clone(),
        });
    }
}

fn activity_btn(
    ui: &mut egui::Ui,
    icon: EditorIcon,
    tooltip: &str,
    active: bool,
    on_click: impl FnOnce(),
) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    if active {
        ui.painter().rect_filled(
            egui::Rect::from_min_max(
                egui::Pos2::new(rect.min.x - 4.0, rect.min.y + 2.0),
                egui::Pos2::new(rect.min.x - 1.5, rect.max.y - 2.0),
            ),
            0.0,
            ACCENT_BLUE,
        );
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, f32::from(theme::RADIUS_MD), theme::BG_ELEVATED);
    }
    let icon_rect = egui::Rect::from_center_size(rect.center(), Vec2::splat(16.0));
    let color = if active {
        theme::TEXT_ON_ACCENT
    } else {
        theme::TEXT_MUTED
    };
    paint_icon_in_rect(ui.painter(), icon_rect, icon, color);
    if resp.on_hover_text(tooltip).clicked() {
        on_click();
    }
}

fn draw_tab_bar(ui: &mut egui::Ui, ui_state: &mut EditorUiState) {
    egui::TopBottomPanel::top("script_multi_tab_bar")
        .exact_height(28.0)
        .frame(
            egui::Frame::NONE
                .fill(BG_TABBAR)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .inner_margin(Margin::symmetric(4, 0)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let mut select_idx: Option<usize> = None;
                let mut close_idx: Option<usize> = None;

                egui::ScrollArea::horizontal()
                    .id_salt("script_tabs_scroll")
                    .max_width((ui.available_width() - 180.0).max(160.0))
                    .show(ui, |ui| {
                        ui.horizontal_centered(|ui| {
                            for (idx, tab) in ui_state.script_workspace.tabs.iter().enumerate() {
                                let active = idx == ui_state.script_workspace.active_tab;
                                let bg = if active { BG_EDITOR } else { BG_TABBAR };

                                let tab_frame = egui::Frame::NONE
                                    .fill(bg)
                                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                                    .inner_margin(Margin::symmetric(8, 3))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 5.0;
                                            let (icon_rect, _) = ui.allocate_exact_size(
                                                Vec2::splat(12.0),
                                                Sense::hover(),
                                            );
                                            paint_icon_in_rect(
                                                ui.painter(),
                                                icon_rect,
                                                EditorIcon::Script,
                                                if tab.is_forgescript() {
                                                    ACCENT_BLUE
                                                } else {
                                                    TEXT_MUTED
                                                },
                                            );

                                            let label = if tab.dirty {
                                                format!("{} ●", tab.file_name())
                                            } else {
                                                tab.file_name().to_owned()
                                            };
                                            let text_resp = ui
                                                .add(
                                                    egui::Label::new(
                                                        RichText::new(label)
                                                            .size(12.5)
                                                            .color(if active {
                                                                Color32::WHITE
                                                            } else {
                                                                TEXT_PRIMARY
                                                            }),
                                                    )
                                                    .sense(Sense::click()),
                                                )
                                                .on_hover_text(&tab.rel_path);
                                            if text_resp.clicked() {
                                                select_idx = Some(idx);
                                            }
                                            if text_resp.middle_clicked() {
                                                close_idx = Some(idx);
                                            }

                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new("×")
                                                            .size(12.0)
                                                            .color(TEXT_MUTED),
                                                    )
                                                    .frame(false),
                                                )
                                                .clicked()
                                            {
                                                close_idx = Some(idx);
                                            }
                                        });
                                    });

                                if active {
                                    let r = tab_frame.response.rect;
                                    ui.painter().line_segment(
                                        [r.left_top(), r.right_top()],
                                        Stroke::new(2.0_f32, ACCENT_BLUE),
                                    );
                                }
                            }
                        });
                    });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_save = ui_state.script_workspace.active_tab().is_some();
                    let dirty = ui_state
                        .script_workspace
                        .active_tab()
                        .is_some_and(|t| t.dirty);
                    if ui
                        .add_enabled(
                            can_save,
                            egui::Button::new(RichText::new("Save").size(12.0).color(if dirty {
                                Color32::WHITE
                            } else {
                                TEXT_PRIMARY
                            }))
                            .fill(if dirty { ACCENT_BLUE } else { BG_INPUT }),
                        )
                        .on_hover_text("Save active file (Ctrl+S)")
                        .clicked()
                    {
                        save_active_tab(ui_state);
                    }

                    let minimap_on = ui_state.script_workspace.show_minimap;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Minimap")
                                    .size(11.5)
                                    .color(if minimap_on { Color32::WHITE } else { TEXT_MUTED }),
                            )
                            .fill(if minimap_on { ACCENT_BLUE } else { BG_INPUT }),
                        )
                        .on_hover_text("Toggle right-side code Minimap")
                        .clicked()
                    {
                        ui_state.script_workspace.show_minimap = !minimap_on;
                    }

                    if ui
                        .add(
                            egui::Button::new(RichText::new("Quick Open").size(11.5))
                                .fill(BG_INPUT),
                        )
                        .on_hover_text("Quick Open project file (Ctrl+P)")
                        .clicked()
                    {
                        ui_state.script_workspace.quick_open_visible = true;
                        ui_state.script_workspace.quick_open_query.clear();
                        ui_state.script_workspace.quick_open_selected = 0;
                        ui_state.script_workspace.quick_open_focus_requested = true;
                    }
                });

                if let Some(idx) = select_idx {
                    ui_state.script_workspace.active_tab = idx;
                }
                if let Some(idx) = close_idx {
                    ui_state.script_workspace.close_tab(idx);
                }
            });
        });
}

fn draw_breadcrumb_bar(
    ui: &mut egui::Ui,
    ui_state: &EditorUiState,
    project: &Project,
    analysis: &rustforge_script::ScriptAnalysis,
) {
    let Some(tab) = ui_state.script_workspace.active_tab() else {
        return;
    };

    egui::TopBottomPanel::top("script_breadcrumb_bar")
        .exact_height(22.0)
        .frame(
            egui::Frame::NONE
                .fill(BG_EDITOR)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .inner_margin(Margin::symmetric(12, 2)),
        )
        .show_inside(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(
                    RichText::new(&project.manifest.name)
                        .size(11.5)
                        .color(TEXT_MUTED),
                );
                for segment in tab.rel_path.split('/') {
                    ui.label(RichText::new(">").size(11.0).color(TEXT_MUTED));
                    ui.label(RichText::new(segment).size(11.5).color(TEXT_PRIMARY));
                }
                if let Some(func_name) = analysis.enclosing_function(tab.cursor_line) {
                    ui.label(RichText::new(">").size(11.0).color(TEXT_MUTED));
                    ui.label(
                        RichText::new(format!("fn {func_name}()"))
                            .monospace()
                            .size(11.5)
                            .color(highlight::SYNTAX_BUILTIN),
                    );
                }
            });
        });
}

fn draw_find_replace_bar(ui: &mut egui::Ui, ui_state: &mut EditorUiState) {
    let matches = ui_state
        .script_workspace
        .active_tab()
        .map(|t| find_all_matches(&t.buffer, &ui_state.script_workspace.find_query))
        .unwrap_or_default();
    let total = matches.len();
    if total > 0 && ui_state.script_workspace.find_match_index >= total {
        ui_state.script_workspace.find_match_index = 0;
    }

    let bar_h = if ui_state.script_workspace.replace_open {
        56.0
    } else {
        30.0
    };

    egui::TopBottomPanel::top("script_find_replace_bar")
        .exact_height(bar_h)
        .frame(
            egui::Frame::NONE
                .fill(BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .inner_margin(Margin::symmetric(10, 4)),
        )
        .show_inside(ui, |ui| {
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    let toggle_lbl = if ui_state.script_workspace.replace_open {
                        "v"
                    } else {
                        ">"
                    };
                    if ui
                        .small_button(toggle_lbl)
                        .on_hover_text("Toggle Replace (Ctrl+H)")
                        .clicked()
                    {
                        ui_state.script_workspace.replace_open =
                            !ui_state.script_workspace.replace_open;
                    }

                    let find_resp = ui.add(
                        egui::TextEdit::singleline(&mut ui_state.script_workspace.find_query)
                            .hint_text("Find...")
                            .desired_width(210.0),
                    );
                    if ui_state.script_workspace.find_focus_requested {
                        find_resp.request_focus();
                        ui_state.script_workspace.find_focus_requested = false;
                    }

                    let count_str = if ui_state.script_workspace.find_query.is_empty() {
                        "0 results".to_owned()
                    } else if total == 0 {
                        "No results".to_owned()
                    } else {
                        format!(
                            "{} of {total}",
                            ui_state.script_workspace.find_match_index + 1
                        )
                    };
                    ui.label(RichText::new(count_str).small().color(TEXT_MUTED));

                    let prev_clicked = ui.small_button("Prev").clicked();
                    let next_clicked = ui.small_button("Next").clicked()
                        || (find_resp.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter)));

                    if (prev_clicked || next_clicked) && total > 0 {
                        if prev_clicked {
                            ui_state.script_workspace.find_match_index =
                                if ui_state.script_workspace.find_match_index == 0 {
                                    total - 1
                                } else {
                                    ui_state.script_workspace.find_match_index - 1
                                };
                        } else {
                            ui_state.script_workspace.find_match_index =
                                (ui_state.script_workspace.find_match_index + 1) % total;
                        }
                        let (s, _) = matches[ui_state.script_workspace.find_match_index];
                        if let Some(tab) = ui_state.script_workspace.active_tab_mut() {
                            let (ln, col) = char_index_to_line_col(&tab.buffer, s);
                            tab.cursor_char = s;
                            tab.selection_end_char = s;
                            tab.cursor_line = ln;
                            tab.cursor_col = col;
                            tab.pending_scroll_line = Some(ln);
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Close (Esc)").clicked() {
                            ui_state.script_workspace.find_open = false;
                            ui_state.script_workspace.replace_open = false;
                        }
                    });
                });

                if ui_state.script_workspace.replace_open {
                    ui.horizontal(|ui| {
                        ui.add_space(22.0);
                        ui.add(
                            egui::TextEdit::singleline(
                                &mut ui_state.script_workspace.replace_text,
                            )
                            .hint_text("Replace with...")
                            .desired_width(210.0),
                        );

                        if ui
                            .add_enabled(total > 0, egui::Button::new("Replace").small())
                            .clicked()
                        {
                            let idx = ui_state.script_workspace.find_match_index.min(total - 1);
                            let (s, e) = matches[idx];
                            let repl = ui_state.script_workspace.replace_text.clone();
                            if let Some(tab) = ui_state.script_workspace.active_tab_mut() {
                                tab.undo_stack.push(tab.buffer.clone(), tab.cursor_char);
                                let (new_buf, new_caret) =
                                    replace_char_range(&tab.buffer, s, e, &repl);
                                tab.buffer = new_buf;
                                tab.dirty = true;
                                tab.cursor_char = new_caret;
                                tab.pending_cursor_char = Some(new_caret);
                            }
                        }

                        if ui
                            .add_enabled(total > 0, egui::Button::new("Replace All").small())
                            .clicked()
                        {
                            let query = ui_state.script_workspace.find_query.clone();
                            let repl = ui_state.script_workspace.replace_text.clone();
                            let mut replaced_count = 0usize;
                            if let Some(tab) = ui_state.script_workspace.active_tab_mut() {
                                tab.undo_stack.push(tab.buffer.clone(), tab.cursor_char);
                                let (new_buf, n) = replace_all_matches(&tab.buffer, &query, &repl);
                                tab.buffer = new_buf;
                                tab.dirty = true;
                                replaced_count = n;
                            }
                            if replaced_count > 0 {
                                ui_state.script_workspace.push_output(format!(
                                    "[Replace All] Replaced {replaced_count} occurrence(s) of '{query}'."
                                ));
                            }
                        }
                    });
                }
            });
        });
}

fn draw_explorer_sidebar(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    project: &Project,
    project_files: &[String],
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("EXPLORER")
                .color(TEXT_MUTED)
                .size(11.0)
                .strong(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button("Refresh")
                .on_hover_text("Rescan project files on disk")
                .clicked()
            {
                ui_state.script_workspace.invalidate_file_cache();
            }
        });
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new(project.manifest.name.to_uppercase())
            .color(TEXT_PRIMARY)
            .size(11.5)
            .strong(),
    );
    ui.add_space(4.0);

    let active_rel = ui_state
        .script_workspace
        .active_tab()
        .map(|t| t.rel_path.clone());

    egui::ScrollArea::vertical()
        .id_salt("script_explorer_tree_scroll")
        .max_height((ui.available_height() - 175.0).max(90.0))
        .show(ui, |ui| {
            // Group files cleanly by top folder (`scripts/`, `scenes/`, root)
            let scripts: Vec<&String> = project_files
                .iter()
                .filter(|p| p.starts_with("scripts/"))
                .collect();
            let scenes: Vec<&String> = project_files
                .iter()
                .filter(|p| p.starts_with("scenes/"))
                .collect();
            let root_files: Vec<&String> = project_files
                .iter()
                .filter(|p| !p.contains('/'))
                .collect();

            egui::CollapsingHeader::new(RichText::new("scripts").color(TEXT_PRIMARY).size(12.5))
                .default_open(true)
                .show(ui, |ui| {
                    if scripts.is_empty() {
                        ui.label(
                            RichText::new("No .rf scripts yet")
                                .color(TEXT_MUTED)
                                .small(),
                        );
                    }
                    for rel in scripts {
                        explorer_file_row(ui, ui_state, project, rel, active_rel.as_deref());
                    }
                });

            egui::CollapsingHeader::new(RichText::new("scenes").color(TEXT_PRIMARY).size(12.5))
                .default_open(false)
                .show(ui, |ui| {
                    for rel in scenes {
                        explorer_file_row(ui, ui_state, project, rel, active_rel.as_deref());
                    }
                });

            for rel in root_files {
                explorer_file_row(ui, ui_state, project, rel, active_rel.as_deref());
            }
        });

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);

    ui.label(
        RichText::new("NEW FORGESCRIPT")
            .color(TEXT_MUTED)
            .size(11.0)
            .strong(),
    );
    ui.add_space(4.0);

    ui.add(
        egui::TextEdit::singleline(&mut ui_state.new_script_name)
            .hint_text("player_controller")
            .desired_width(ui.available_width()),
    );
    ui.add_space(4.0);

    egui::ComboBox::from_id_salt("new_script_preset_combo")
        .width(ui.available_width())
        .selected_text(ui_state.new_script_preset.label())
        .show_ui(ui, |ui| {
            for preset in ScriptPreset::ALL {
                ui.selectable_value(
                    &mut ui_state.new_script_preset,
                    preset,
                    preset.label(),
                );
            }
        });
    ui.add_space(4.0);

    let has_sel = ui_state.selected_entity.is_some();
    if has_sel {
        ui.checkbox(
            &mut ui_state.attach_new_script_to_selected,
            "Attach to selected object",
        );
    }
    ui.add_space(4.0);

    let valid = !ui_state.new_script_name.trim().is_empty();
    if ui
        .add_enabled(
            valid,
            egui::Button::new(RichText::new("+ Create Script").color(Color32::WHITE))
                .min_size(Vec2::new(ui.available_width(), 24.0))
                .fill(ACCENT_BLUE),
        )
        .clicked()
    {
        let attach_to = if has_sel && ui_state.attach_new_script_to_selected {
            ui_state.selected_entity
        } else {
            None
        };
        ui_state.push_action(EditorAction::CreateScriptFile {
            name: ui_state.new_script_name.trim().to_owned(),
            preset: ui_state.new_script_preset,
            attach_to,
        });
    }
}

fn explorer_file_row(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    project: &Project,
    rel: &str,
    active_rel: Option<&str>,
) {
    let selected = active_rel == Some(rel);
    let fname = rel.rsplit('/').next().unwrap_or(rel);
    let resp = egui::Frame::NONE
        .fill(if selected {
            ACCENT_BLUE
        } else {
            Color32::TRANSPARENT
        })
        .corner_radius(CornerRadius::same(2))
        .inner_margin(Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 4.0).max(80.0));
            ui.horizontal(|ui| {
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                paint_icon_in_rect(
                    ui.painter(),
                    icon_rect,
                    EditorIcon::Script,
                    if selected { Color32::WHITE } else { TEXT_MUTED },
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(fname)
                            .monospace()
                            .size(12.5)
                            .color(if selected { Color32::WHITE } else { TEXT_PRIMARY }),
                    )
                    .truncate()
                    .selectable(false),
                );
            });
        })
        .response
        .interact(Sense::click());

    if resp.clicked() {
        open_project_file_in_tab(ui_state, project, rel);
    }
}

fn draw_search_sidebar(ui: &mut egui::Ui, ui_state: &mut EditorUiState) {
    ui.label(
        RichText::new("SEARCH IN FILE")
            .color(TEXT_MUTED)
            .size(11.0)
            .strong(),
    );
    ui.add_space(6.0);
    ui.add(
        egui::TextEdit::singleline(&mut ui_state.script_workspace.find_query)
            .hint_text("Search text...")
            .desired_width(ui.available_width()),
    );
    ui.add_space(4.0);
    ui.add(
        egui::TextEdit::singleline(&mut ui_state.script_workspace.replace_text)
            .hint_text("Replace with...")
            .desired_width(ui.available_width()),
    );
    ui.add_space(6.0);

    let Some(tab) = ui_state.script_workspace.active_tab() else {
        ui.label(RichText::new("Open a file to search.").color(TEXT_MUTED).small());
        return;
    };

    let matches = find_all_matches(&tab.buffer, &ui_state.script_workspace.find_query);
    ui.label(
        RichText::new(format!("{} match(es) in {}", matches.len(), tab.file_name()))
            .small()
            .color(TEXT_MUTED),
    );
    ui.separator();

    let mut jump_target: Option<(usize, usize)> = None;
    let lines: Vec<&str> = tab.buffer.split('\n').collect();
    egui::ScrollArea::vertical()
        .id_salt("script_search_results_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for &(s, _) in matches.iter().take(100) {
                let (ln, col) = char_index_to_line_col(&tab.buffer, s);
                let preview = lines
                    .get(ln.saturating_sub(1))
                    .copied()
                    .unwrap_or("")
                    .trim();
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{ln:>3}: {preview}"))
                                .monospace()
                                .size(11.5)
                                .color(TEXT_PRIMARY),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    jump_target = Some((ln, col));
                }
            }
        });

    if let Some((ln, col)) = jump_target {
        ui_state.script_workspace.jump_active_to(ln, col);
    }
}

fn draw_api_docs_sidebar(ui: &mut egui::Ui) {
    ui.label(
        RichText::new("FORGESCRIPT API")
            .color(TEXT_MUTED)
            .size(11.0)
            .strong(),
    );
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("script_api_ref_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(RichText::new("ENTITY (self.*)").small().strong().color(theme::ACCENT_BLUE));
            for prop in SELF_PROPERTIES {
                ui.label(
                    RichText::new(format!("self.{}", prop.name))
                        .monospace()
                        .size(12.0)
                        .color(highlight::SYNTAX_SELF),
                );
                ui.label(RichText::new(prop.detail).small().color(TEXT_MUTED));
                ui.add_space(3.0);
            }
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(4.0);
            ui.label(RichText::new("BUILT-IN FUNCTIONS").small().strong().color(theme::ACCENT_BLUE));
            for sym in BUILTIN_FUNCTIONS {
                ui.label(
                    RichText::new(sym.snippet)
                        .monospace()
                        .size(12.0)
                        .color(highlight::SYNTAX_BUILTIN),
                );
                ui.label(RichText::new(sym.detail).small().color(TEXT_MUTED));
                ui.add_space(4.0);
            }
        });
}

fn draw_quick_open_palette(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    project: &Project,
    project_files: &[String],
) {
    let query_lower = ui_state
        .script_workspace
        .quick_open_query
        .trim()
        .to_ascii_lowercase();
    let filtered: Vec<&String> = project_files
        .iter()
        .filter(|path| {
            query_lower.is_empty() || path.to_ascii_lowercase().contains(&query_lower)
        })
        .collect();

    if !filtered.is_empty() && ui_state.script_workspace.quick_open_selected >= filtered.len() {
        ui_state.script_workspace.quick_open_selected = 0;
    }

    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown))
        && !filtered.is_empty()
    {
        ui_state.script_workspace.quick_open_selected =
            (ui_state.script_workspace.quick_open_selected + 1) % filtered.len();
    }
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp))
        && !filtered.is_empty()
    {
        ui_state.script_workspace.quick_open_selected =
            if ui_state.script_workspace.quick_open_selected == 0 {
                filtered.len() - 1
            } else {
                ui_state.script_workspace.quick_open_selected - 1
            };
    }

    let mut chosen_path: Option<String> = None;
    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
        if let Some(p) = filtered.get(ui_state.script_workspace.quick_open_selected) {
            chosen_path = Some((*p).clone());
        }
    }

    let screen = ctx.screen_rect();
    let palette_w = 460.0_f32.min(screen.width() - 32.0);
    let pos = egui::Pos2::new(screen.center().x - palette_w * 0.5, screen.top() + 56.0);

    egui::Area::new(egui::Id::new("rustforge_quick_open_palette"))
        .fixed_pos(pos)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(BG_SIDEBAR)
                .stroke(Stroke::new(1.0_f32, ACCENT_BLUE))
                .corner_radius(CornerRadius::same(3))
                .inner_margin(Margin::same(8))
                .show(ui, |ui| {
                    ui.set_width(palette_w);
                    let input_resp = ui.add(
                        egui::TextEdit::singleline(
                            &mut ui_state.script_workspace.quick_open_query,
                        )
                        .hint_text("Quick Open — type a project file name (Esc to close)")
                        .desired_width(palette_w),
                    );
                    if ui_state.script_workspace.quick_open_focus_requested {
                        input_resp.request_focus();
                        ui_state.script_workspace.quick_open_focus_requested = false;
                    }
                    ui.add_space(4.0);

                    egui::ScrollArea::vertical()
                        .id_salt("quick_open_list_scroll")
                        .max_height(220.0)
                        .show(ui, |ui| {
                            if filtered.is_empty() {
                                ui.label(
                                    RichText::new("No matching files in project.")
                                        .color(TEXT_MUTED)
                                        .small(),
                                );
                            }
                            for (idx, rel) in filtered.iter().enumerate() {
                                let selected =
                                    idx == ui_state.script_workspace.quick_open_selected;
                                let row = egui::Frame::NONE
                                    .fill(if selected {
                                        ACCENT_BLUE
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .corner_radius(CornerRadius::same(2))
                                    .inner_margin(Margin::symmetric(6, 4))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            RichText::new(rel.as_str())
                                                .monospace()
                                                .size(12.5)
                                                .color(if selected {
                                                    Color32::WHITE
                                                } else {
                                                    TEXT_PRIMARY
                                                }),
                                        );
                                    })
                                    .response
                                    .interact(Sense::click());
                                if row.clicked() {
                                    chosen_path = Some((*rel).clone());
                                }
                            }
                        });
                });
        });

    if let Some(rel) = chosen_path {
        open_project_file_in_tab(ui_state, project, &rel);
        ui_state.script_workspace.quick_open_visible = false;
    }
}

/// Opens any text file inside `project.root_dir` into a Script Editor tab.
pub fn open_project_file_in_tab(ui_state: &mut EditorUiState, project: &Project, rel_path: &str) {
    let normalized = rel_path.replace('\\', "/");
    let full = project.root_dir.join(&normalized);
    match std::fs::read_to_string(&full) {
        Ok(content) => {
            ui_state.script_workspace.open_or_focus_tab(&normalized, content);
            ui_state
                .script_workspace
                .push_output(format!("[Opened] {normalized}"));
        }
        Err(err) => {
            ui_state
                .script_workspace
                .push_output(format!("[Error] Could not open {normalized}: {err}"));
        }
    }
}

/// Collects project-relative text files (`scripts/*.rf`, `scenes/*.ron`, `rustforge.ron`, etc.).
fn collect_project_text_files(project: &Project) -> Vec<String> {
    let mut out = Vec::new();
    collect_recursive(&project.root_dir, &project.root_dir, &mut out);
    out.sort();
    out
}

fn collect_recursive(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "builds" {
            continue;
        }
        if path.is_dir() {
            collect_recursive(root, &path, out);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let ext_lower = ext.to_ascii_lowercase();
            if matches!(ext_lower.as_str(), "rf" | "ron" | "json" | "wgsl" | "txt" | "md") {
                if let Ok(rel) = path.strip_prefix(root) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
}
