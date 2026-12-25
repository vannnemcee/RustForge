//! Single-source-of-truth dark visual theme for the RustForge native desktop editor.
//!
//! All UI colors, spacing tokens (multiples of 4 px), typography sizes (13 px body),
//! row heights (22–24 px), and corner radii (maximum 3 px) live exclusively in this module.
//! Panels MUST reference constants from `theme` rather than hardcoding `Color32` literals.

use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, Style, TextStyle, Visuals};

/// Consistent display version string shown across title bar, Hub, menu bar, status bar, and About.
pub const DISPLAY_VERSION: &str = "v1.1.0 Alpha";

// ---------------------------------------------------------------------------
// Geometry, Spacing (4 px multiples), Row Heights (22–24 px), & Font Sizes
// ---------------------------------------------------------------------------

/// Base spacing unit (`4 px`).
pub const SPACE_XS: f32 = 4.0;
/// Small spacing (`8 px`).
pub const SPACE_SM: f32 = 8.0;
/// Medium spacing (`12 px`).
pub const SPACE_MD: f32 = 12.0;
/// Large spacing (`16 px`).
pub const SPACE_LG: f32 = 16.0;

/// Standard interactive row height (`24 px`).
pub const ROW_HEIGHT: f32 = 24.0;
/// Compact interactive row / control height (`22 px`).
pub const ROW_HEIGHT_COMPACT: f32 = 22.0;

/// Standard body, button, and monospace UI font size (`13 px`).
pub const FONT_BODY: f32 = 13.0;
/// Small secondary/metadata font size (`11.5 px`).
pub const FONT_SMALL: f32 = 11.5;
/// Section heading font size (`15 px`).
pub const FONT_HEADING: f32 = 15.0;
/// Primary monospace code font size (`13 px`).
pub const CODE_FONT_SIZE: f32 = 13.0;
/// Code editor vertical line height (`22 px`) for comfortable VS Code-style breathing room.
pub const CODE_LINE_HEIGHT: f32 = 22.0;

/// Small corner radius (`2 px`).
pub const RADIUS_SM: u8 = 2;
/// Maximum allowed corner radius across the entire UI (`3 px`).
pub const RADIUS_MD: u8 = 3;

// ---------------------------------------------------------------------------
// Core Neutral Palette & Single Accent (`#3B78C2`)
// ---------------------------------------------------------------------------

/// Base canvas / window / code editor background (`#1E1E1E`).
pub const BG_BASE: Color32 = Color32::from_rgb(30, 30, 30);
/// Panel / sidebar / dock / tab bar surface (`#252526`).
pub const BG_PANEL: Color32 = Color32::from_rgb(37, 37, 38);
/// Secondary flat container surface (`#252526`).
pub const BG_CARD: Color32 = Color32::from_rgb(37, 37, 38);
/// Input field and standard control fill (`#3C3C3C`).
pub const BG_CONTROL: Color32 = Color32::from_rgb(60, 60, 60);
/// Hovered control / button surface (`#46464A`).
pub const BG_ELEVATED: Color32 = Color32::from_rgb(70, 70, 74);
/// Active line highlight in code editor and dense table hover (`#2A2D2E`).
pub const BG_ACTIVE_LINE: Color32 = Color32::from_rgb(42, 45, 46);
/// Subtle separator and border stroke (`#3F3F46`).
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(63, 63, 70);
/// Subtle top/bottom hairline for active code line (`#383B3D`).
pub const BORDER_ACTIVE_LINE: Color32 = Color32::from_rgb(56, 59, 61);
/// Primary foreground text (`#CCCCCC`).
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(204, 204, 204);
/// High-contrast text for active tabs and active line numbers (`#E6E6E6`).
pub const TEXT_BRIGHT: Color32 = Color32::from_rgb(230, 230, 230);
/// White text placed on top of accent fills (`#FFFFFF`).
pub const TEXT_ON_ACCENT: Color32 = Color32::WHITE;
/// Muted secondary text & inactive line numbers (`#8E8E94`).
pub const TEXT_MUTED: Color32 = Color32::from_rgb(142, 142, 148);
/// Dimmed text for inactive/disabled hierarchy items (`#68686E`).
pub const TEXT_DIM: Color32 = Color32::from_rgb(104, 104, 110);

/// Helper to construct premultiplied translucent `Color32` in `const` contexts.
const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let pr = ((r as u16 * a as u16 + 127) / 255) as u8;
    let pg = ((g as u16 * a as u16 + 127) / 255) as u8;
    let pb = ((b as u16 * a as u16 + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(pr, pg, pb, a)
}

/// Single primary UI accent color (`#3B78C2`).
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(59, 120, 194);
/// Pressed/active variant of the single primary accent (`#2E61A0`).
pub const ACCENT_BLUE_ACTIVE: Color32 = Color32::from_rgb(46, 97, 160);
/// Translucent primary accent highlight (minimap active line, subtle active tint).
pub const ACCENT_BLUE_TINT: Color32 = rgba(59, 120, 194, 70);
/// Subtle badge/tag text tint for autocomplete kind column.
pub const ACCENT_BLUE_SOFT: Color32 = Color32::from_rgb(130, 175, 225);

// ---------------------------------------------------------------------------
// Semantic Status Tokens (Diagnostics, Console, Play/Stop, Warnings)
// ---------------------------------------------------------------------------

/// Positive / Play-mode / Parse-OK status indicator.
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(64, 176, 104);
/// Warning / Paused / Missing-prerequisite indicator.
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(214, 157, 46);
/// Error / Destructive / Red squiggle indicator.
pub const ACCENT_RED: Color32 = Color32::from_rgb(224, 82, 82);
/// Solid destructive action button fill (Stop / Delete confirm / Muted).
pub const BTN_DANGER: Color32 = Color32::from_rgb(150, 46, 52);
/// Subtle warning banner fill (used for Hub prerequisite notice).
pub const BG_WARN_BANNER: Color32 = Color32::from_rgb(46, 40, 28);
/// Subtle error banner fill.
pub const BG_ERROR_BANNER: Color32 = Color32::from_rgb(50, 32, 34);
/// Translucent floating HUD / overlay background (`#1E1E1E` @ 86% alpha).
pub const OVERLAY_BG: Color32 = rgba(30, 30, 30, 220);
/// Translucent Play-mode viewport border/badge tint.
pub const OVERLAY_PLAY_BG: Color32 = rgba(24, 52, 36, 220);
/// Translucent Paused-mode viewport border/badge tint.
pub const OVERLAY_PAUSE_BG: Color32 = rgba(54, 42, 22, 220);

// ---------------------------------------------------------------------------
// Code Editor Syntax & Minimap Tokens
// ---------------------------------------------------------------------------

/// Syntax comment token color.
pub const SYNTAX_COMMENT: Color32 = Color32::from_rgb(106, 153, 85);
/// Syntax keyword token color.
pub const SYNTAX_KEYWORD: Color32 = Color32::from_rgb(197, 134, 192);
/// Syntax `self` / type token color.
pub const SYNTAX_SELF: Color32 = Color32::from_rgb(78, 201, 176);
/// Syntax built-in API / lifecycle function token color.
pub const SYNTAX_BUILTIN: Color32 = Color32::from_rgb(220, 220, 170);
/// Syntax string literal token color.
pub const SYNTAX_STRING: Color32 = Color32::from_rgb(206, 145, 120);
/// Syntax number / bool literal token color.
pub const SYNTAX_NUMBER: Color32 = Color32::from_rgb(181, 206, 168);
/// Syntax punctuation / operator token color.
pub const SYNTAX_PUNCT: Color32 = Color32::from_rgb(180, 180, 180);
/// Syntax default identifier token color.
pub const SYNTAX_IDENT: Color32 = Color32::from_rgb(212, 212, 212);
/// Vertical indent guide stroke in the code editor.
pub const INDENT_GUIDE: Color32 = Color32::from_rgb(52, 52, 58);
/// Find match highlight fill behind code text.
pub const FIND_MATCH_BG: Color32 = Color32::from_rgba_premultiplied(155, 110, 35, 75);
/// Active Find match highlight fill behind code text.
pub const FIND_ACTIVE_BG: Color32 = Color32::from_rgba_premultiplied(210, 145, 40, 130);
/// Minimap viewport slider fill (idle).
pub const MINIMAP_SLIDER_IDLE: Color32 = rgba(160, 160, 165, 36);
/// Minimap viewport slider fill (hovered).
pub const MINIMAP_SLIDER_HOVER: Color32 = rgba(160, 160, 165, 56);
/// Minimap viewport slider fill (dragged).
pub const MINIMAP_SLIDER_DRAG: Color32 = rgba(160, 160, 165, 80);

// ---------------------------------------------------------------------------
// Scene Viewport Gizmo, Grid & Selection Wireframe Tokens
// ---------------------------------------------------------------------------

/// 3D/2D selected object outline orange (Unity/Blender wireframe outline).
pub const SELECTION_ORANGE: Color32 = Color32::from_rgb(255, 165, 38);
/// Subtle outer stroke for viewport selection outline.
pub const SELECTION_OUTLINE_SOFT: Color32 = rgba(255, 165, 38, 90);
/// Gizmo X-axis red.
pub const GIZMO_AXIS_X: Color32 = Color32::from_rgb(224, 82, 82);
/// Gizmo Y-axis green.
pub const GIZMO_AXIS_Y: Color32 = Color32::from_rgb(64, 176, 104);
/// Gizmo Z-axis blue.
pub const GIZMO_AXIS_Z: Color32 = Color32::from_rgb(59, 120, 194);
/// Hovered/active gizmo handle yellow highlight.
pub const GIZMO_HOT: Color32 = Color32::from_rgb(245, 212, 74);
/// 3D floor grid X origin axis line.
pub const GIZMO_GRID_X: Color32 = rgba(224, 82, 82, 165);
/// 3D floor grid Z origin axis line.
pub const GIZMO_GRID_Z: Color32 = rgba(59, 120, 194, 165);
/// 2D world grid Y origin axis line.
pub const GIZMO_GRID_Y: Color32 = rgba(64, 176, 104, 140);
/// Major floor/2D grid line.
pub const GIZMO_GRID_MAJOR: Color32 = rgba(145, 150, 162, 75);
/// Minor floor/2D grid line.
pub const GIZMO_GRID_MINOR: Color32 = rgba(125, 130, 142, 38);
/// 3D gizmo rotation snap/halo ring.
pub const GIZMO_RING: Color32 = rgba(245, 212, 74, 180);
/// 3D asset preview wireframe mesh color.
pub const PREVIEW_WIREFRAME: Color32 = Color32::from_rgb(120, 168, 224);

// ---------------------------------------------------------------------------
// Performance Profiler Chart Tokens
// ---------------------------------------------------------------------------

/// 16.67 ms (60 FPS) target line in profiler chart.
pub const PROFILER_BUDGET_LINE: Color32 = rgba(214, 157, 46, 115);
/// 16.67 ms label tint in profiler chart.
pub const PROFILER_BUDGET_TEXT: Color32 = rgba(214, 157, 46, 190);
/// Background track for subsystem timing bars.
pub const PROFILER_BAR_TRACK: Color32 = Color32::from_rgb(44, 44, 48);

/// Returns `color` with an adjusted alpha byte (keeps all color derivation inside `theme`).
#[must_use]
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Applies the unified RustForge dark tool theme to an [`egui::Context`].
pub fn apply_rustforge_theme(ctx: &egui::Context) {
    let mut style = Style::default();
    let mut visuals = Visuals::dark();

    visuals.dark_mode = true;
    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_PANEL;
    visuals.extreme_bg_color = BG_BASE;
    visuals.faint_bg_color = BG_ACTIVE_LINE;
    visuals.code_bg_color = BG_BASE;

    visuals.window_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_MD);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS_MD);
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.window_shadow = egui::epaint::Shadow::NONE;

    visuals.selection.bg_fill = ACCENT_BLUE;
    visuals.selection.stroke = Stroke::new(1.0_f32, TEXT_ON_ACCENT);

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS_SM);

    visuals.widgets.inactive.bg_fill = BG_CONTROL;
    visuals.widgets.inactive.weak_bg_fill = BG_CONTROL;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(RADIUS_MD);

    visuals.widgets.hovered.bg_fill = BG_ELEVATED;
    visuals.widgets.hovered.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT_ON_ACCENT);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(RADIUS_MD);

    visuals.widgets.active.bg_fill = ACCENT_BLUE_ACTIVE;
    visuals.widgets.active.weak_bg_fill = ACCENT_BLUE_ACTIVE;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT_ON_ACCENT);
    visuals.widgets.active.corner_radius = CornerRadius::same(RADIUS_MD);

    visuals.widgets.open.bg_fill = BG_ELEVATED;
    visuals.widgets.open.weak_bg_fill = BG_ELEVATED;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT_ON_ACCENT);
    visuals.widgets.open.corner_radius = CornerRadius::same(RADIUS_MD);

    style.visuals = visuals;

    // Typography: crisp 13 px tool density
    style.text_styles.insert(
        TextStyle::Body,
        FontId::new(FONT_BODY, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(FONT_BODY, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(CODE_FONT_SIZE, FontFamily::Monospace),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(FONT_SMALL, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(FONT_HEADING, FontFamily::Proportional),
    );

    // Spacing: strict 4 px multiples & 22–24 px row density
    style.spacing.item_spacing = egui::vec2(SPACE_SM, SPACE_XS);
    style.spacing.button_padding = egui::vec2(SPACE_SM, SPACE_XS);
    style.spacing.window_margin = Margin::same(SPACE_MD as i8);
    style.spacing.indent = SPACE_LG;
    style.spacing.interact_size = egui::vec2(40.0, ROW_HEIGHT_COMPACT);
    style.spacing.combo_height = 200.0;

    ctx.set_style(style);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_fase4_exact_palette_spacing_font_and_radius_contract() {
        assert_eq!(BG_BASE, Color32::from_rgb(0x1E, 0x1E, 0x1E));
        assert_eq!(BG_PANEL, Color32::from_rgb(0x25, 0x25, 0x26));
        assert_eq!(BG_CONTROL, Color32::from_rgb(0x3C, 0x3C, 0x3C));
        assert_eq!(BORDER_SUBTLE, Color32::from_rgb(0x3F, 0x3F, 0x46));
        assert_eq!(TEXT_PRIMARY, Color32::from_rgb(0xCC, 0xCC, 0xCC));
        assert_eq!(ACCENT_BLUE, Color32::from_rgb(0x3B, 0x78, 0xC2));

        assert!((FONT_BODY - 13.0).abs() < f32::EPSILON);
        assert!(RADIUS_MD <= 3);
        assert!((22.0..=24.0).contains(&ROW_HEIGHT));
        assert!((22.0..=24.0).contains(&ROW_HEIGHT_COMPACT));
        for sp in [SPACE_XS, SPACE_SM, SPACE_MD, SPACE_LG] {
            assert!((sp % 4.0).abs() < f32::EPSILON, "spacing {sp} must be a multiple of 4");
        }
    }
}
