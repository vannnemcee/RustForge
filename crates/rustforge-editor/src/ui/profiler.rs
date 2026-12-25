//! Live Performance Profiler & Memory Telemetry window powered by [`FrameProfiler`].

use egui::{Color32, CornerRadius, Margin, Pos2, Rect, RichText, Stroke};
use rustforge_assets::AssetManager;
use rustforge_core::FrameProfiler;

use crate::history::UndoHistory;
use crate::ui::theme;
use crate::ui::{EditorAction, EditorUiState, ViewportStats};

/// Draws the floating Performance Profiler window when `ui_state.show_profiler_window` is true.
pub fn draw_profiler_window(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    profiler: &FrameProfiler,
    stats: &ViewportStats,
    asset_manager: &AssetManager,
    history: &UndoHistory,
) {
    if !ui_state.show_profiler_window {
        return;
    }

    let mut open = ui_state.show_profiler_window;
    let mut reset_requested = false;

    egui::Window::new("Performance Profiler")
        .open(&mut open)
        .default_width(390.0)
        .resizable(true)
        .show(ctx, |ui| {
            let summary = profiler.summary();

            // 1. Top FPS & Frame-Time Metrics Grid
            ui.horizontal(|ui| {
                let fps_color = if summary.avg_fps >= 55.0 {
                    theme::ACCENT_GREEN
                } else if summary.avg_fps >= 30.0 {
                    theme::ACCENT_AMBER
                } else {
                    theme::ACCENT_RED
                };
                ui.label(
                    RichText::new(format!("{:.1} FPS", summary.avg_fps))
                        .color(fps_color)
                        .monospace()
                        .strong()
                        .size(18.0),
                );
                ui.separator();
                ui.label(
                    RichText::new(format!("1% Low: {:.1} FPS", summary.one_percent_low_fps))
                        .color(theme::ACCENT_BLUE)
                        .monospace()
                        .strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Reset").clicked() {
                        reset_requested = true;
                    }
                });
            });

            ui.label(
                RichText::new(format!(
                    "Frame ms — Avg: {:.2} | Min: {:.2} | Max: {:.2} ({} samples)",
                    summary.avg_frame_ms,
                    if summary.sample_count > 0 {
                        summary.min_frame_ms
                    } else {
                        0.0
                    },
                    summary.max_frame_ms,
                    summary.sample_count
                ))
                .color(theme::TEXT_MUTED)
                .monospace()
                .small(),
            );

            ui.add_space(6.0);

            // 2. 120-Frame Frame-Time Sparkline Graph
            let graph_height = 76.0_f32;
            let (rect, _resp) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), graph_height),
                egui::Sense::hover(),
            );
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, CornerRadius::same(theme::RADIUS_MD), theme::BG_BASE);
            painter.rect_stroke(
                rect,
                CornerRadius::same(theme::RADIUS_MD),
                Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
                egui::StrokeKind::Inside,
            );

            let max_scale_ms = summary.max_frame_ms.clamp(20.0, 100.0);
            // 16.67 ms (60 FPS) budget reference line
            let budget_y = rect.bottom() - (16.67_f32 / max_scale_ms).clamp(0.0, 1.0) * rect.height();
            painter.line_segment(
                [Pos2::new(rect.left(), budget_y), Pos2::new(rect.right(), budget_y)],
                Stroke::new(1.0_f32, theme::PROFILER_BUDGET_LINE),
            );
            painter.text(
                Pos2::new(rect.left() + 4.0, budget_y - 2.0),
                egui::Align2::LEFT_BOTTOM,
                "16.7ms (60 FPS)",
                egui::FontId::monospace(9.5),
                theme::PROFILER_BUDGET_TEXT,
            );

            let samples: Vec<_> = profiler.iter().copied().collect();
            if !samples.is_empty() {
                let count = samples.len().max(1);
                let bar_w = (rect.width() / count as f32).max(1.5);
                for (i, sample) in samples.iter().enumerate() {
                    let frac = (sample.total_ms / max_scale_ms).clamp(0.02, 1.0);
                    let x0 = rect.left() + i as f32 * bar_w;
                    let x1 = (x0 + bar_w - 0.5).max(x0 + 1.0).min(rect.right());
                    let y0 = rect.bottom() - frac * rect.height();
                    let bar_color = if sample.total_ms <= 16.67 {
                        theme::ACCENT_GREEN
                    } else if sample.total_ms <= 33.33 {
                        theme::ACCENT_AMBER
                    } else {
                        theme::ACCENT_RED
                    };
                    painter.rect_filled(
                        Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, rect.bottom())),
                        CornerRadius::ZERO,
                        bar_color,
                    );
                }
            }

            ui.add_space(6.0);

            // 3. Subsystem Timing Breakdown Bars
            ui.label(RichText::new("Subsystem Breakdown (Avg ms)").strong().small());
            let total_ref = (summary.avg_update_ms + summary.avg_ui_ms + summary.avg_render_ms)
                .max(0.01);
            draw_timing_bar(
                ui,
                "Update / Physics",
                summary.avg_update_ms,
                total_ref,
                theme::ACCENT_GREEN,
            );
            draw_timing_bar(ui, "Editor UI (egui)", summary.avg_ui_ms, total_ref, theme::ACCENT_AMBER);
            draw_timing_bar(
                ui,
                "GPU Render / Present",
                summary.avg_render_ms,
                total_ref,
                theme::ACCENT_BLUE,
            );

            ui.separator();

            // 4. GPU, Asset Cache & Memory Resource Telemetry
            ui.label(RichText::new("GPU & Memory Resources").strong().small());
            let cache_stats = asset_manager.stats();
            egui::Frame::NONE
                .fill(theme::BG_BASE)
                .corner_radius(CornerRadius::same(theme::RADIUS_MD))
                .inner_margin(Margin::symmetric(8, 4))
                .show(ui, |ui| {
                    egui::Grid::new("profiler_resource_grid")
                        .num_columns(2)
                        .spacing([18.0, 3.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("GPU Adapter").color(theme::TEXT_MUTED).small());
                            ui.label(RichText::new(&stats.adapter_name).monospace().small());
                            ui.end_row();

                            ui.label(RichText::new("Scene Entities").color(theme::TEXT_MUTED).small());
                            ui.label(
                                RichText::new(format!(
                                    "{} (Phys2D: {}, Phys3D: {})",
                                    stats.entity_count,
                                    stats.physics_2d_bodies,
                                    stats.physics_3d_bodies
                                ))
                                .monospace()
                                .small(),
                            );
                            ui.end_row();

                            ui.label(RichText::new("3D GPU Buffers").color(theme::TEXT_MUTED).small());
                            ui.label(
                                RichText::new(format!(
                                    "{} meshes | {} materials | {} textures",
                                    stats.gpu_3d_meshes,
                                    stats.gpu_3d_materials,
                                    stats.gpu_3d_textures
                                ))
                                .monospace()
                                .small(),
                            );
                            ui.end_row();

                            ui.label(RichText::new("2D GPU & Draw Calls").color(theme::TEXT_MUTED).small());
                            ui.label(
                                RichText::new(format!(
                                    "{} cached tex | {} sprites | {} draws",
                                    stats.gpu_2d_textures_cached,
                                    stats.sprites_2d,
                                    stats.draw_calls_2d
                                ))
                                .monospace()
                                .small(),
                            );
                            ui.end_row();

                            ui.label(RichText::new("CPU Asset Cache").color(theme::TEXT_MUTED).small());
                            ui.label(
                                RichText::new(format!(
                                    "{} tex, {} models (hits: {}, misses: {})",
                                    cache_stats.cached_textures,
                                    cache_stats.cached_models,
                                    cache_stats.cache_hits,
                                    cache_stats.cache_misses
                                ))
                                .monospace()
                                .small(),
                            );
                            ui.end_row();

                            ui.label(RichText::new("Audio & Undo Stack").color(theme::TEXT_MUTED).small());
                            ui.label(
                                RichText::new(format!(
                                    "{} clips cached | Undo: {} / Redo: {}",
                                    stats.audio_clips_cached,
                                    history.undo_count(),
                                    history.redo_count()
                                ))
                                .monospace()
                                .small(),
                            );
                            ui.end_row();
                        });
                });
        });

    ui_state.show_profiler_window = open;
    if reset_requested {
        ui_state.push_action(EditorAction::ResetProfiler);
    }
}

fn draw_timing_bar(ui: &mut egui::Ui, label: &str, ms: f32, total_ms: f32, color: Color32) {
    let pct = (ms / total_ms).clamp(0.0, 1.0);
    ui.horizontal(|ui| {
        ui.add_sized(
            [132.0, 16.0],
            egui::Label::new(RichText::new(label).small().color(theme::TEXT_PRIMARY)),
        );
        let bar_width = (ui.available_width() - 64.0).max(40.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(bar_width, 10.0), egui::Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(
            rect,
            CornerRadius::same(theme::RADIUS_MD),
            theme::PROFILER_BAR_TRACK,
        );
        let fill_rect = Rect::from_min_max(
            rect.min,
            Pos2::new(rect.left() + rect.width() * pct, rect.bottom()),
        );
        painter.rect_filled(fill_rect, CornerRadius::same(3), color);
        ui.label(RichText::new(format!("{ms:.2} ms")).monospace().small());
    });
}
