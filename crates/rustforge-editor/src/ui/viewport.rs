//! Central Live Scene Viewport embedding the offscreen 2D/3D GPU texture,
//! live FPS & rendering telemetry overlay, 2D/3D grids, XYZ axis triad,
//! direct object picking, interactive Move/Rotate/Scale gizmos, and asset drop targets.

use egui::{Color32, CornerRadius, Margin, RichText, Stroke};
use rustforge_core::{Vec3, WorkspaceMode};
use rustforge_renderer_2d::Camera2D;
use rustforge_renderer_3d::Camera3D;
use rustforge_scene::Scene;

use crate::ui::gizmo;
use crate::ui::theme;
use crate::ui::{EditorAction, EditorUiState, ViewportStats};

/// Draws the Scene Viewport contents inside a dockable `egui_dock` tab and updates
/// viewport size, hover/focus, gizmo manipulation, object picking, and asset drop targets.
#[allow(clippy::too_many_arguments)]
pub fn draw_viewport_contents(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    camera_2d: &Camera2D,
    camera_3d: &Camera3D,
    viewport_texture: egui::TextureId,
    stats: &ViewportStats,
) {
            // Compact viewport header bar with workspace-specific quick toggles + Grid/Snap
            // Uses `horizontal_wrapped` so controls never overlap or clip at 1280x720 or 125%/150% DPI.
            egui::Frame::NONE
                .fill(theme::BG_PANEL)
                .inner_margin(Margin::symmetric(8, 4))
                .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let mode_badge = match stats.workspace {
                            WorkspaceMode::Mode2D => RichText::new("2D VIEWPORT")
                                .color(theme::ACCENT_AMBER)
                                .strong(),
                            WorkspaceMode::Mode3D => RichText::new("3D VIEWPORT")
                                .color(theme::ACCENT_BLUE)
                                .strong(),
                        };
                        ui.label(mode_badge);
                        ui.separator();

                        ui.checkbox(&mut ui_state.show_grid, "Grid (G)");
                        ui.checkbox(&mut ui_state.grid_snap_enabled, "Snap (X)");

                        match stats.workspace {
                            WorkspaceMode::Mode2D => {
                                egui::ComboBox::from_id_salt("snap_2d_step")
                                    .width(56.0)
                                    .selected_text(format!("{}px", ui_state.grid_snap_2d as i32))
                                    .show_ui(ui, |ui| {
                                        for step in [8.0_f32, 16.0, 24.0, 48.0] {
                                            ui.selectable_value(
                                                &mut ui_state.grid_snap_2d,
                                                step,
                                                format!("{}px", step as i32),
                                            );
                                        }
                                    });
                                ui.separator();
                                if ui
                                    .selectable_label(stats.lighting_2d_enabled, "Lighting (L)")
                                    .clicked()
                                {
                                    ui_state.push_action(EditorAction::ToggleLighting2D);
                                }
                                if ui
                                    .selectable_label(stats.pixel_perfect_2d, "Pixel-Perfect (P)")
                                    .clicked()
                                {
                                    ui_state.push_action(EditorAction::TogglePixelPerfect2D);
                                }
                            }
                            WorkspaceMode::Mode3D => {
                                egui::ComboBox::from_id_salt("snap_3d_step")
                                    .width(54.0)
                                    .selected_text(format!("{:.2}", ui_state.grid_snap_3d))
                                    .show_ui(ui, |ui| {
                                        for step in [0.25_f32, 0.5, 1.0] {
                                            ui.selectable_value(
                                                &mut ui_state.grid_snap_3d,
                                                step,
                                                format!("{step:.2}"),
                                            );
                                        }
                                    });
                                ui.separator();
                                let proj_label = if stats.ortho_3d {
                                    "Ortho (O)"
                                } else {
                                    "Persp (O)"
                                };
                                if ui.button(proj_label).clicked() {
                                    ui_state.push_action(EditorAction::ToggleProjection3D);
                                }
                                if ui
                                    .selectable_label(stats.skybox_3d_enabled, "Skybox (B)")
                                    .clicked()
                                {
                                    ui_state.push_action(EditorAction::ToggleSkybox3D);
                                }
                                if ui
                                    .selectable_label(stats.shadows_3d_enabled, "Shadows")
                                    .on_hover_text("Toggle 2048x2048 3D PCF directional shadows")
                                    .clicked()
                                {
                                    ui_state.push_action(EditorAction::ToggleShadows3D);
                                }
                            }
                        }

                        if ui.button("Reset Cam (Shift+R)").clicked() {
                            ui_state.push_action(EditorAction::ResetCamera);
                        }

                        ui.separator();
                        ui.checkbox(&mut ui_state.panels.stats_overlay, "FPS");
                        ui.checkbox(&mut ui_state.show_profiler_window, "Profiler");
                    });
                });

            // Live GPU texture viewport area
            let available = ui.available_size();
            let pixels_per_point = ctx.pixels_per_point();
            let phys_w = (available.x * pixels_per_point).round().max(1.0) as u32;
            let phys_h = (available.y * pixels_per_point).round().max(1.0) as u32;
            ui_state.viewport_physical_size = (phys_w, phys_h);

            let (rect, response) = ui.allocate_exact_size(available, egui::Sense::click_and_drag());
            ui_state.viewport_hovered = response.hovered();
            ui_state.viewport_focused = response.has_focus() || response.hovered();

            ui.painter().image(
                viewport_texture,
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );

            // Handle Asset Browser -> Scene Viewport Drag-and-Drop placement!
            if let Some(asset_path) = ui_state.dragging_asset.clone() {
                if let Some(pointer) = ctx.input(|i| i.pointer.hover_pos()) {
                    if rect.contains(pointer) {
                        ui.painter().rect_stroke(
                            rect.shrink(3.0),
                            4.0,
                            Stroke::new(2.0_f32, theme::ACCENT_BLUE),
                            egui::StrokeKind::Inside,
                        );
                        if ctx.input(|i| i.pointer.primary_released()) {
                            let ext = asset_path
                                .extension()
                                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                                .unwrap_or_default();
                            match ext.as_str() {
                                "glb" | "gltf" => {
                                    let (ro, rd) = gizmo::screen_ray_3d(camera_3d, rect, pointer);
                                    let mut drop_pos =
                                        gizmo::intersect_ray_plane_y(ro, rd, 0.0)
                                            .unwrap_or(Vec3::new(0.0, 0.0, 1.5));
                                    if ui_state.grid_snap_enabled {
                                        drop_pos.x = gizmo::snap_value(drop_pos.x, ui_state.grid_snap_3d);
                                        drop_pos.z = gizmo::snap_value(drop_pos.z, ui_state.grid_snap_3d);
                                    }
                                    ui_state.push_action(EditorAction::SpawnGlbModelAt {
                                        path: asset_path,
                                        position: drop_pos,
                                    });
                                }
                                "png" | "jpg" | "jpeg" => {
                                    let mut pos_2d =
                                        gizmo::viewport_to_world_2d(camera_2d, rect, pointer);
                                    if ui_state.grid_snap_enabled {
                                        pos_2d.x = gizmo::snap_value(pos_2d.x, ui_state.grid_snap_2d);
                                        pos_2d.y = gizmo::snap_value(pos_2d.y, ui_state.grid_snap_2d);
                                    }
                                    ui_state.push_action(EditorAction::SpawnSpriteFromTexture {
                                        path: asset_path,
                                        position: pos_2d,
                                    });
                                }
                                "ron" => {
                                    ui_state.push_action(EditorAction::LoadScenePath(asset_path));
                                }
                                _ => {}
                            }
                            ui_state.dragging_asset = None;
                        }
                    }
                }
            } else {
                // Draw Grids, XYZ Axis Indicator, Selection Highlights, and Interactive Gizmos + Picking
                gizmo::draw_and_interact_viewport_overlays(
                    ui,
                    rect,
                    &response,
                    ui_state,
                    scene,
                    camera_2d,
                    camera_3d,
                    stats.workspace,
                );
            }

            // Live On-Screen FPS & Rendering Telemetry Overlay (top-left of viewport)
            if ui_state.panels.stats_overlay && rect.width() > 140.0 && rect.height() > 80.0 {
                let overlay_pos = rect.min + egui::vec2(10.0, 10.0);
                egui::Area::new(egui::Id::new("viewport_fps_overlay"))
                    .fixed_pos(overlay_pos)
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::NONE
                            .fill(theme::OVERLAY_BG)
                            .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(theme::RADIUS_MD))
                            .inner_margin(Margin::symmetric(8, 4))
                            .show(ui, |ui| {
                                let fps_color = if stats.fps >= 55.0 {
                                    theme::ACCENT_GREEN
                                } else if stats.fps >= 30.0 {
                                    theme::ACCENT_AMBER
                                } else {
                                    theme::ACCENT_RED
                                };
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{:.0} FPS", stats.fps))
                                            .color(fps_color)
                                            .monospace()
                                            .strong()
                                            .size(15.0),
                                    );
                                    ui.label(
                                        RichText::new(format!("({:.2} ms)", stats.frame_ms))
                                            .color(theme::TEXT_MUTED)
                                            .monospace()
                                            .small(),
                                    );
                                });

                                let detail = match stats.workspace {
                                    WorkspaceMode::Mode2D => format!(
                                        "2D | Sprites: {} | Draws: {} | Tiles: {} | Tool: {}",
                                        stats.sprites_2d,
                                        stats.draw_calls_2d,
                                        stats.tilemap_tiles,
                                        ui_state.active_tool.label()
                                    ),
                                    WorkspaceMode::Mode3D => format!(
                                        "3D | Meshes: {} | Tris: {} | Phys3D: {} | Tool: {}",
                                        stats.meshes_3d,
                                        stats.triangles_3d,
                                        stats.physics_3d_bodies,
                                        ui_state.active_tool.label()
                                    ),
                                };
                                ui.label(
                                    RichText::new(detail)
                                        .color(theme::TEXT_PRIMARY)
                                        .monospace()
                                        .small(),
                                );
                            });
                    });
            }

            // Isolated Play Mode / Paused visual border & status banner
            if ui_state.sim_state != crate::ui::SimulationState::Editing {
                let (border_col, banner_text) = match ui_state.sim_state {
                    crate::ui::SimulationState::Playing => (
                        theme::ACCENT_GREEN,
                        "PLAY MODE — Isolated Runtime (Changes revert on Stop)",
                    ),
                    crate::ui::SimulationState::Paused => (
                        theme::ACCENT_AMBER,
                        "PAUSED — Runtime State Preserved (Resume or Stop)",
                    ),
                    crate::ui::SimulationState::Editing => (Color32::TRANSPARENT, ""),
                };
                ui.painter().rect_stroke(
                    rect.shrink(1.5),
                    0.0,
                    Stroke::new(2.5_f32, border_col),
                    egui::StrokeKind::Inside,
                );
                if rect.width() > 360.0 {
                    let banner_pos = egui::pos2(rect.center().x - 160.0, rect.min.y + 10.0);
                    egui::Area::new(egui::Id::new("viewport_runtime_banner"))
                        .fixed_pos(banner_pos)
                        .interactable(false)
                        .show(ctx, |ui| {
                            egui::Frame::NONE
                                .fill(if ui_state.sim_state == crate::ui::SimulationState::Playing {
                                    theme::OVERLAY_PLAY_BG
                                } else {
                                    theme::OVERLAY_PAUSE_BG
                                })
                                .stroke(Stroke::new(1.0_f32, border_col))
                                .corner_radius(CornerRadius::same(theme::RADIUS_MD))
                                .inner_margin(Margin::symmetric(8, 4))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(banner_text)
                                            .color(border_col)
                                            .strong()
                                            .small(),
                                    );
                                });
                        });
                }
            }

            // Bottom-left viewport interaction hint pill
            if rect.width() > 260.0 && rect.height() > 100.0 {
                let hint_pos = egui::pos2(rect.min.x + 10.0, rect.max.y - 28.0);
                let hint = match stats.workspace {
                    WorkspaceMode::Mode2D => {
                        "Q/W/E/R: Pan/Move/Rot/Scale | F: Focus | RMB+WASD: Fly | Scroll: Zoom"
                    }
                    WorkspaceMode::Mode3D => {
                        "Q/W/E/R: Pan/Move/Rot/Scale | F: Focus | RMB+WASD: Fly | MMB: Pan"
                    }
                };
                egui::Area::new(egui::Id::new("viewport_hint_overlay"))
                    .fixed_pos(hint_pos)
                    .interactable(false)
                    .show(ctx, |ui| {
                        egui::Frame::NONE
                            .fill(theme::OVERLAY_BG)
                            .corner_radius(CornerRadius::same(theme::RADIUS_MD))
                            .inner_margin(Margin::symmetric(8, 3))
                            .show(ui, |ui| {
                                ui.label(RichText::new(hint).color(theme::TEXT_MUTED).small());
                            });
                    });
            }
}
