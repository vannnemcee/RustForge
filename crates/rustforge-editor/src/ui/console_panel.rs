//! Unity-style **Console** panel with Info/Warning/Error filters, Clear, search,
//! and click-to-open script errors at the exact line inside the built-in Script Editor.

use egui::RichText;
use rustforge_core::{ConsoleLogLevel, clear_console_logs, console_logs};

use crate::ui::icons::{EditorIcon, draw_icon};
use crate::ui::theme;
use crate::ui::{EditorAction, EditorUiState};

/// Draws the Console panel contents inside a dockable tab.
pub fn draw_console_panel(ui: &mut egui::Ui, ui_state: &mut EditorUiState) {
    let entries = console_logs();
    let mut info_count = 0usize;
    let mut warn_count = 0usize;
    let mut err_count = 0usize;
    for e in &entries {
        match e.level {
            ConsoleLogLevel::Error => err_count += 1,
            ConsoleLogLevel::Warn => warn_count += 1,
            ConsoleLogLevel::Info => info_count += 1,
            ConsoleLogLevel::Debug | ConsoleLogLevel::Trace => {}
        }
    }

    ui.horizontal_wrapped(|ui| {
        if ui.button("Clear").clicked() {
            clear_console_logs();
        }
        ui.separator();
        ui.checkbox(&mut ui_state.console_show_info, format!("Info ({info_count})"));
        ui.checkbox(&mut ui_state.console_show_warn, format!("Warning ({warn_count})"));
        ui.checkbox(&mut ui_state.console_show_error, format!("Error ({err_count})"));
        ui.checkbox(&mut ui_state.console_show_debug, "Debug");
        ui.separator();
        ui.checkbox(&mut ui_state.console_auto_scroll, "Auto-scroll");
        ui.separator();
        let search_w = ui.available_width().clamp(110.0, 200.0);
        ui.add(
            egui::TextEdit::singleline(&mut ui_state.console_search)
                .hint_text("Filter console...")
                .desired_width(search_w),
        );
    });
    ui.separator();

    let search = ui_state.console_search.trim().to_ascii_lowercase();

    egui::ScrollArea::vertical()
        .id_salt("console_log_scroll")
        .auto_shrink([false, false])
        .stick_to_bottom(ui_state.console_auto_scroll)
        .show(ui, |ui| {
            for entry in entries {
                let show = match entry.level {
                    ConsoleLogLevel::Error => ui_state.console_show_error,
                    ConsoleLogLevel::Warn => ui_state.console_show_warn,
                    ConsoleLogLevel::Info => ui_state.console_show_info,
                    ConsoleLogLevel::Debug | ConsoleLogLevel::Trace => ui_state.console_show_debug,
                };
                if !show {
                    continue;
                }
                if !search.is_empty()
                    && !entry.message.to_ascii_lowercase().contains(&search)
                    && !entry.target.to_ascii_lowercase().contains(&search)
                {
                    continue;
                }

                let (icon, color) = match entry.level {
                    ConsoleLogLevel::Error => (EditorIcon::Error, theme::ACCENT_RED),
                    ConsoleLogLevel::Warn => (EditorIcon::Warn, theme::ACCENT_AMBER),
                    ConsoleLogLevel::Info => (EditorIcon::Info, theme::ACCENT_BLUE),
                    ConsoleLogLevel::Debug | ConsoleLogLevel::Trace => {
                        (EditorIcon::Info, theme::TEXT_MUTED)
                    }
                };

                let script_loc = parse_script_error_location(&entry.message);

                ui.horizontal_wrapped(|ui| {
                    draw_icon(ui, icon, 13.0, color);
                    ui.label(
                        RichText::new(&entry.target)
                            .color(theme::TEXT_MUTED)
                            .monospace()
                            .small(),
                    );
                    if let Some((path, line)) = script_loc {
                        let resp = ui
                            .add(
                                egui::Button::new(
                                    RichText::new(&entry.message).monospace().color(color),
                                )
                                .frame(false),
                            )
                            .on_hover_text(format!("Click to open {path} at line {line}"));
                        if resp.clicked() {
                            ui_state.script_jump_to_line = Some(line);
                            ui_state.push_action(EditorAction::OpenScriptInEditor(path));
                        }
                    } else {
                        ui.label(RichText::new(&entry.message).monospace());
                    }
                });
            }
        });
}

/// Extracts `(script_path, 1_based_line)` from ForgeScript error log messages such as
/// `[Script 'scripts/player.rf' on 'Hero'] Line 12: parse error — ...`.
#[must_use]
pub fn parse_script_error_location(message: &str) -> Option<(String, usize)> {
    let rf_end = message.find(".rf")? + 3;
    let prefix = &message[..rf_end];
    let start = prefix
        .rfind(['\'', '"', ' ', '['])
        .map_or(0, |i| i + 1);
    let path = prefix[start..].replace('\\', "/");
    if path.is_empty() {
        return None;
    }

    let line = message
        .find("Line ")
        .and_then(|idx| {
            let digits: String = message[idx + 5..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            digits.parse::<usize>().ok()
        })
        .unwrap_or(1);

    Some((path, line.max(1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_script_path_and_line_from_runtime_error_message() {
        let msg = "[Script 'scripts/player.rf' on 'Hero'] Line 14: runtime error — undefined variable";
        assert_eq!(
            parse_script_error_location(msg),
            Some(("scripts/player.rf".to_owned(), 14))
        );
        assert_eq!(parse_script_error_location("Regular engine info log"), None);
    }
}
