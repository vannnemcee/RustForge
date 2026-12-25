//! Consistent, license-free monochrome geometric vector icon set rendered via `egui::Painter`.
//!
//! Avoids emoji and bitmap icon mismatches while staying crisp at 100%, 125%, and 150% DPI.

use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, Ui, Vec2};

/// Semantic icon categories used consistently across Hierarchy, Project, Toolbar, and Console.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorIcon {
    /// Generic empty GameObject transform node.
    Empty,
    /// 3D Mesh / Cube primitive.
    Cube3D,
    /// 2D Sprite object.
    Sprite2D,
    /// 2D or 3D Camera.
    Camera,
    /// 2D or 3D Light source.
    Light,
    /// ForgeScript (`.rf`) script file or component.
    Script,
    /// Closed directory folder.
    Folder,
    /// Open directory folder.
    FolderOpen,
    /// Texture / image asset (`.png`, `.jpg`).
    Texture,
    /// Audio clip asset (`.wav`, `.ogg`, `.mp3`, `.flac`).
    Audio,
    /// Serialized scene file (`.ron`, `.json`).
    Scene,
    /// WGSL shader file.
    Shader,
    /// Generic binary/text file.
    File,
    /// Info log badge.
    Info,
    /// Warning log badge.
    Warn,
    /// Error log badge.
    Error,
    /// Magnifying glass search icon.
    Search,
    /// Bottom terminal / output console icon.
    Terminal,
}

/// Allocates a `size x size` logical box and paints a crisp vector [`EditorIcon`].
pub fn draw_icon(ui: &mut Ui, icon: EditorIcon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint_icon_in_rect(ui.painter(), rect, icon, color);
}

/// Paints a crisp monochrome vector [`EditorIcon`] centered inside `rect`.
pub fn paint_icon_in_rect(
    painter: &egui::Painter,
    rect: Rect,
    icon: EditorIcon,
    color: Color32,
) {
    let r = rect.shrink(rect.width() * 0.14);
    let c = r.center();
    let w = r.width();
    let h = r.height();
    let stroke = Stroke::new((rect.width() * 0.095).clamp(1.1, 1.8), color);

    match icon {
        EditorIcon::Empty => {
            painter.circle_stroke(c, w * 0.34, stroke);
            painter.line_segment([Pos2::new(c.x - w * 0.48, c.y), Pos2::new(c.x + w * 0.48, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - h * 0.48), Pos2::new(c.x, c.y + h * 0.48)], stroke);
        }
        EditorIcon::Cube3D => {
            // Isometric wireframe cube outline
            let top = Pos2::new(c.x, r.top());
            let left_top = Pos2::new(r.left(), r.top() + h * 0.28);
            let right_top = Pos2::new(r.right(), r.top() + h * 0.28);
            let mid = Pos2::new(c.x, r.top() + h * 0.54);
            let left_bot = Pos2::new(r.left(), r.bottom() - h * 0.24);
            let right_bot = Pos2::new(r.right(), r.bottom() - h * 0.24);
            let bot = Pos2::new(c.x, r.bottom());

            for [a, b] in [
                [top, left_top],
                [top, right_top],
                [left_top, mid],
                [right_top, mid],
                [left_top, left_bot],
                [right_top, right_bot],
                [mid, bot],
                [left_bot, bot],
                [right_bot, bot],
            ] {
                painter.line_segment([a, b], stroke);
            }
        }
        EditorIcon::Sprite2D => {
            painter.rect_stroke(r, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
            painter.line_segment(
                [Pos2::new(r.left() + 1.5, r.bottom() - 2.0), Pos2::new(c.x - 1.0, c.y)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - 1.0, c.y), Pos2::new(c.x + 1.5, r.bottom() - 2.5)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + 0.5, c.y + 1.0), Pos2::new(r.right() - 1.5, r.bottom() - 2.0)],
                stroke,
            );
            painter.circle_filled(Pos2::new(r.right() - w * 0.26, r.top() + h * 0.28), w * 0.10, color);
        }
        EditorIcon::Camera => {
            let body = Rect::from_min_max(
                Pos2::new(r.left(), r.top() + h * 0.20),
                Pos2::new(r.left() + w * 0.68, r.bottom() - h * 0.20),
            );
            painter.rect_stroke(body, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
            let lens_a = Pos2::new(body.right(), c.y - h * 0.14);
            let lens_b = Pos2::new(r.right(), r.top() + h * 0.22);
            let lens_c = Pos2::new(r.right(), r.bottom() - h * 0.22);
            let lens_d = Pos2::new(body.right(), c.y + h * 0.14);
            for [a, b] in [[lens_a, lens_b], [lens_b, lens_c], [lens_c, lens_d]] {
                painter.line_segment([a, b], stroke);
            }
        }
        EditorIcon::Light => {
            painter.circle_stroke(c, w * 0.24, stroke);
            for idx in 0..8 {
                let ang = (idx as f32) * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(ang.cos(), ang.sin());
                painter.line_segment([c + dir * (w * 0.34), c + dir * (w * 0.49)], stroke);
            }
        }
        EditorIcon::Script => {
            // Code angle brackets `< / >`
            painter.line_segment([Pos2::new(r.left() + w * 0.28, r.top() + h * 0.24), Pos2::new(r.left(), c.y)], stroke);
            painter.line_segment([Pos2::new(r.left(), c.y), Pos2::new(r.left() + w * 0.28, r.bottom() - h * 0.24)], stroke);
            painter.line_segment([Pos2::new(r.right() - w * 0.28, r.top() + h * 0.24), Pos2::new(r.right(), c.y)], stroke);
            painter.line_segment([Pos2::new(r.right(), c.y), Pos2::new(r.right() - w * 0.28, r.bottom() - h * 0.24)], stroke);
            painter.line_segment(
                [Pos2::new(c.x + w * 0.10, r.top() + h * 0.16), Pos2::new(c.x - w * 0.10, r.bottom() - h * 0.16)],
                stroke,
            );
        }
        EditorIcon::Folder | EditorIcon::FolderOpen => {
            let tab_r = r.left() + w * 0.44;
            let top_y = r.top() + h * 0.14;
            let body_top = r.top() + h * 0.30;
            let pts = [
                Pos2::new(r.left(), body_top),
                Pos2::new(r.left(), top_y),
                Pos2::new(tab_r, top_y),
                Pos2::new(tab_r + w * 0.10, body_top),
                Pos2::new(r.right(), body_top),
                Pos2::new(r.right(), r.bottom() - h * 0.10),
                Pos2::new(r.left(), r.bottom() - h * 0.10),
                Pos2::new(r.left(), body_top),
            ];
            for seg in pts.windows(2) {
                painter.line_segment([seg[0], seg[1]], stroke);
            }
            if icon == EditorIcon::FolderOpen {
                painter.line_segment(
                    [Pos2::new(r.left() + w * 0.14, c.y + h * 0.05), Pos2::new(r.right() - w * 0.08, c.y + h * 0.05)],
                    stroke,
                );
            }
        }
        EditorIcon::Texture => {
            painter.rect_stroke(r, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
            painter.line_segment([Pos2::new(c.x, r.top()), Pos2::new(c.x, r.bottom())], stroke);
            painter.line_segment([Pos2::new(r.left(), c.y), Pos2::new(r.right(), c.y)], stroke);
        }
        EditorIcon::Audio => {
            // Sound wave bars
            for (dx, half_h) in [(-0.34, 0.18), (-0.12, 0.38), (0.12, 0.46), (0.34, 0.24)] {
                let x = c.x + w * dx;
                painter.line_segment(
                    [Pos2::new(x, c.y - h * half_h), Pos2::new(x, c.y + h * half_h)],
                    stroke,
                );
            }
        }
        EditorIcon::Scene => {
            painter.rect_stroke(r, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
            painter.circle_stroke(c, w * 0.22, stroke);
        }
        EditorIcon::Shader => {
            let pts = [
                Pos2::new(c.x, r.top()),
                Pos2::new(r.right(), c.y),
                Pos2::new(c.x, r.bottom()),
                Pos2::new(r.left(), c.y),
                Pos2::new(c.x, r.top()),
            ];
            for seg in pts.windows(2) {
                painter.line_segment([seg[0], seg[1]], stroke);
            }
        }
        EditorIcon::File => {
            let fold = w * 0.28;
            let pts = [
                Pos2::new(r.left() + w * 0.12, r.top()),
                Pos2::new(r.right() - fold - w * 0.08, r.top()),
                Pos2::new(r.right() - w * 0.08, r.top() + fold),
                Pos2::new(r.right() - w * 0.08, r.bottom()),
                Pos2::new(r.left() + w * 0.12, r.bottom()),
                Pos2::new(r.left() + w * 0.12, r.top()),
            ];
            for seg in pts.windows(2) {
                painter.line_segment([seg[0], seg[1]], stroke);
            }
        }
        EditorIcon::Info => {
            painter.circle_stroke(c, w * 0.44, stroke);
            painter.circle_filled(Pos2::new(c.x, c.y - h * 0.20), w * 0.08, color);
            painter.line_segment(
                [Pos2::new(c.x, c.y - h * 0.04), Pos2::new(c.x, c.y + h * 0.25)],
                stroke,
            );
        }
        EditorIcon::Warn => {
            let a = Pos2::new(c.x, r.top());
            let b = Pos2::new(r.right(), r.bottom() - h * 0.06);
            let d = Pos2::new(r.left(), r.bottom() - h * 0.06);
            painter.line_segment([a, b], stroke);
            painter.line_segment([b, d], stroke);
            painter.line_segment([d, a], stroke);
            painter.line_segment(
                [Pos2::new(c.x, c.y - h * 0.12), Pos2::new(c.x, c.y + h * 0.14)],
                stroke,
            );
            painter.circle_filled(Pos2::new(c.x, c.y + h * 0.28), w * 0.07, color);
        }
        EditorIcon::Error => {
            painter.circle_stroke(c, w * 0.44, stroke);
            let d = w * 0.20;
            painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], stroke);
            painter.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], stroke);
        }
        EditorIcon::Search => {
            let lens_center = Pos2::new(c.x - w * 0.10, c.y - h * 0.10);
            let radius = w * 0.30;
            painter.circle_stroke(lens_center, radius, stroke);
            let handle_start = Pos2::new(lens_center.x + radius * 0.72, lens_center.y + radius * 0.72);
            let handle_end = Pos2::new(r.right() - w * 0.04, r.bottom() - h * 0.04);
            painter.line_segment([handle_start, handle_end], stroke);
        }
        EditorIcon::Terminal => {
            painter.rect_stroke(r, CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
            let p1 = Pos2::new(r.left() + w * 0.20, r.top() + h * 0.32);
            let p2 = Pos2::new(r.left() + w * 0.44, c.y);
            let p3 = Pos2::new(r.left() + w * 0.20, r.bottom() - h * 0.32);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
            painter.line_segment(
                [
                    Pos2::new(r.left() + w * 0.52, r.bottom() - h * 0.28),
                    Pos2::new(r.right() - w * 0.16, r.bottom() - h * 0.28),
                ],
                stroke,
            );
        }
    }
}
