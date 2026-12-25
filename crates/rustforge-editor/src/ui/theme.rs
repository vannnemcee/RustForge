//! Modern dark visual design system for the RustForge native desktop editor.

use egui::{Color32, CornerRadius, Margin, Stroke, Style, Visuals};

/// Primary accent blue used for selections and active controls.
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(59, 130, 246);
/// Warm RustForge amber accent used for play/warning highlights.
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
/// Emerald green used for Play mode and positive status indicators.
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(34, 197, 94);
/// Crimson red used for errors and X-axis badges.
pub const ACCENT_RED: Color32 = Color32::from_rgb(239, 68, 68);
/// Deep panel background surface.
pub const BG_PANEL: Color32 = Color32::from_rgb(22, 24, 30);
/// Recessed control / input background surface.
pub const BG_CONTROL: Color32 = Color32::from_rgb(30, 33, 43);
/// Elevated widget / hovered control surface.
pub const BG_ELEVATED: Color32 = Color32::from_rgb(42, 47, 61);
/// Subtle panel separator and border stroke color.
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(52, 57, 72);
/// Muted secondary text color.
pub const TEXT_MUTED: Color32 = Color32::from_rgb(148, 156, 174);
/// Crisp primary foreground text color.
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(230, 234, 242);

/// Applies the RustForge modern dark editor theme to an [`egui::Context`].
pub fn apply_rustforge_theme(ctx: &egui::Context) {
    let mut style = Style::default();
    let mut visuals = Visuals::dark();

    visuals.dark_mode = true;
    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = Color32::from_rgb(26, 29, 37);
    visuals.extreme_bg_color = Color32::from_rgb(15, 17, 22);
    visuals.faint_bg_color = Color32::from_rgb(28, 31, 40);
    visuals.code_bg_color = Color32::from_rgb(18, 20, 26);

    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.window_corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(59, 130, 246, 85);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT_BLUE);

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(4);

    visuals.widgets.inactive.bg_fill = BG_CONTROL;
    visuals.widgets.inactive.weak_bg_fill = BG_CONTROL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(46, 51, 66));
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(4);

    visuals.widgets.hovered.bg_fill = BG_ELEVATED;
    visuals.widgets.hovered.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(4);

    visuals.widgets.active.bg_fill = Color32::from_rgb(48, 86, 158);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(48, 86, 158);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(4);

    visuals.widgets.open.bg_fill = BG_ELEVATED;
    visuals.widgets.open.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.open.corner_radius = CornerRadius::same(4);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(6.0, 5.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.spacing.window_margin = Margin::same(10);
    style.spacing.indent = 16.0;

    ctx.set_style(style);
}
