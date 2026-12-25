//! Bottom panel inside the fullscreen VS Code-style Script Editor workspace:
//! **Problems** (real parser diagnostics with click-to-jump), **Output** (script log),
//! and **Console** (shared RustForge Engine runtime console).

use egui::{Color32, Margin, RichText, Stroke};
use rustforge_script::{DiagnosticSeverity, ScriptAnalysis, analyze_script};

use super::state::ScriptBottomTab;
use crate::ui::{EditorUiState, console_panel, theme};

/// Renders the resizable bottom panel (`Problems | Output | Console`) inside the Script workspace.
pub fn draw_script_bottom_panel(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    active_analysis: &ScriptAnalysis,
) {
    if !ui_state.script_workspace.bottom_panel_open {
        return;
    }

    // Aggregate problems across all open `.rf` tabs (using `active_analysis` for the active tab)
    let mut all_problems: Vec<(usize, String, usize, usize, DiagnosticSeverity, String)> =
        Vec::new();
    let active_idx = ui_state.script_workspace.active_tab;
    for (idx, tab) in ui_state.script_workspace.tabs.iter().enumerate() {
        if !tab.is_forgescript() {
            continue;
        }
        if idx == active_idx {
            for d in &active_analysis.diagnostics {
                all_problems.push((
                    idx,
                    tab.rel_path.clone(),
                    d.line,
                    d.col,
                    d.severity,
                    d.message.clone(),
                ));
            }
        } else {
            let a = analyze_script(&tab.buffer);
            for d in a.diagnostics {
                all_problems.push((idx, tab.rel_path.clone(), d.line, d.col, d.severity, d.message));
            }
        }
    }

    let problem_count = all_problems.len();
    let console_count = rustforge_core::console_logs().len();

    egui::TopBottomPanel::bottom("script_editor_bottom_panel")
        .resizable(true)
        .default_height(155.0)
        .height_range(96.0..=340.0)
        .frame(
            egui::Frame::NONE
                .fill(theme::BG_PANEL)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .inner_margin(Margin::same(0)),
        )
        .show_inside(ui, |ui| {
            // Tab header bar
            egui::Frame::NONE
                .fill(theme::BG_BASE)
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        bottom_tab_btn(
                            ui,
                            &mut ui_state.script_workspace.bottom_tab,
                            ScriptBottomTab::Problems,
                            &format!("PROBLEMS ({problem_count})"),
                        );
                        bottom_tab_btn(
                            ui,
                            &mut ui_state.script_workspace.bottom_tab,
                            ScriptBottomTab::Output,
                            "OUTPUT",
                        );
                        bottom_tab_btn(
                            ui,
                            &mut ui_state.script_workspace.bottom_tab,
                            ScriptBottomTab::Console,
                            &format!("CONSOLE ({console_count})"),
                        );

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .small_button("×")
                                .on_hover_text("Hide bottom panel (Ctrl+J)")
                                .clicked()
                            {
                                ui_state.script_workspace.bottom_panel_open = false;
                            }
                            if ui_state.script_workspace.bottom_tab == ScriptBottomTab::Output
                                && ui.small_button("Clear").clicked()
                            {
                                ui_state.script_workspace.output_lines.clear();
                            }
                        });
                    });
                });

            // Active bottom tab body
            egui::Frame::NONE
                .inner_margin(Margin::symmetric(8, 6))
                .show(ui, |ui| match ui_state.script_workspace.bottom_tab {
                    ScriptBottomTab::Problems => {
                        if all_problems.is_empty() {
                            ui.label(
                                RichText::new(
                                    "No problems detected in open ForgeScript files.",
                                )
                                .color(theme::TEXT_MUTED)
                                .small(),
                            );
                        } else {
                            let mut jump_target: Option<(usize, usize, usize)> = None;
                            egui::ScrollArea::vertical()
                                .id_salt("script_problems_scroll")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for (tab_i, rel, line, col, sev, msg) in &all_problems {
                                        let (tag, color) = match sev {
                                            DiagnosticSeverity::Error => ("ERR", theme::ACCENT_RED),
                                            DiagnosticSeverity::Warning => ("WRN", theme::ACCENT_AMBER),
                                        };
                                        let row = ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(tag)
                                                    .monospace()
                                                    .strong()
                                                    .color(color)
                                                    .small(),
                                            );
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(format!(
                                                            "{msg}   [{rel}  Ln {line}, Col {col}]"
                                                        ))
                                                        .color(theme::TEXT_PRIMARY)
                                                        .small(),
                                                    )
                                                    .frame(false),
                                                )
                                                .clicked()
                                            {
                                                jump_target = Some((*tab_i, *line, *col));
                                            }
                                        });
                                        let _ = row;
                                    }
                                });
                            if let Some((tab_i, line, col)) = jump_target {
                                ui_state.script_workspace.active_tab = tab_i;
                                ui_state.script_workspace.jump_active_to(line, col);
                            }
                        }
                    }
                    ScriptBottomTab::Output => {
                        egui::ScrollArea::vertical()
                            .id_salt("script_output_scroll")
                            .stick_to_bottom(true)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                for line in &ui_state.script_workspace.output_lines {
                                    ui.label(
                                        RichText::new(line)
                                            .monospace()
                                            .small()
                                            .color(theme::TEXT_PRIMARY),
                                    );
                                }
                            });
                    }
                    ScriptBottomTab::Console => {
                        console_panel::draw_console_panel(ui, ui_state);
                    }
                });
        });
}

fn bottom_tab_btn(
    ui: &mut egui::Ui,
    current: &mut ScriptBottomTab,
    target: ScriptBottomTab,
    label: &str,
) {
    let active = *current == target;
    let btn = egui::Button::new(
        RichText::new(label)
            .size(theme::FONT_SMALL)
            .strong()
            .color(if active {
                theme::TEXT_ON_ACCENT
            } else {
                theme::TEXT_MUTED
            }),
    )
    .fill(if active {
        theme::ACCENT_BLUE
    } else {
        Color32::TRANSPARENT
    });
    if ui.add(btn).clicked() {
        *current = target;
    }
}
