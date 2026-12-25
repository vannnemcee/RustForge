//! Bottom dock panel hosting the Project Asset Browser (with cached thumbnails,
//! live 2D/3D Asset Preview pane, and Asset Importer modal) and the Live Engine Console.

use std::path::{Path, PathBuf};

use egui::{Color32, ColorImage, CornerRadius, Margin, Pos2, Rect, RichText, Stroke, TextureOptions};
use rustforge_assets::{AssetId, AssetKind, AssetManager, ModelData};
use rustforge_core::{ConsoleLogLevel, Vec2, Vec3, clear_console_logs, console_logs};

use crate::ui::theme;
use crate::ui::{AssetEntry, AssetFilter, AssetViewMode, BottomTab, EditorAction, EditorUiState};

/// Draws the bottom resizable dock containing the Asset Browser and Console tabs.
pub fn draw_bottom_dock(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    asset_manager: &mut AssetManager,
) {
    egui::TopBottomPanel::bottom("rustforge_bottom_dock")
        .resizable(true)
        .default_height(215.0)
        .height_range(140.0..=400.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(
                        ui_state.bottom_tab == BottomTab::AssetBrowser,
                        RichText::new("Asset Browser").strong(),
                    )
                    .clicked()
                {
                    ui_state.bottom_tab = BottomTab::AssetBrowser;
                }

                let log_count = console_logs().len();
                if ui
                    .selectable_label(
                        ui_state.bottom_tab == BottomTab::Console,
                        RichText::new(format!("Console ({log_count})")).strong(),
                    )
                    .clicked()
                {
                    ui_state.bottom_tab = BottomTab::Console;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Hide").clicked() {
                        ui_state.panels.bottom_dock = false;
                    }
                    if ui_state.bottom_tab == BottomTab::AssetBrowser {
                        let cache = asset_manager.stats();
                        if ui
                            .small_button("Clear Cache")
                            .on_hover_text("Clear CPU texture/model and UI thumbnail caches")
                            .clicked()
                        {
                            ui_state.push_action(EditorAction::ClearAssetCache);
                        }
                        ui.label(
                            RichText::new(format!(
                                "Registry: {} | Cache: {} tex, {} models (Hits {} / Miss {})",
                                cache.registered_assets,
                                cache.cached_textures,
                                cache.cached_models,
                                cache.cache_hits,
                                cache.cache_misses
                            ))
                            .color(theme::TEXT_MUTED)
                            .small(),
                        );
                    }
                });
            });
            ui.separator();

            match ui_state.bottom_tab {
                BottomTab::AssetBrowser => draw_asset_browser(ctx, ui, ui_state, asset_manager),
                BottomTab::Console => draw_console(ui, ui_state),
            }
        });
}

fn ensure_thumbnail(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    asset_manager: &mut AssetManager,
    path: &Path,
) -> Option<egui::TextureId> {
    let id = AssetId::from_path(path);
    if let Some(handle) = ui_state.thumbnails.get(&id) {
        return Some(handle.id());
    }
    let img = asset_manager.load_texture(path).ok()?;
    let color_img = ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.pixels(),
    );
    let handle = ctx.load_texture(
        format!("asset_thumb_{id}"),
        color_img,
        TextureOptions::NEAREST,
    );
    let tex_id = handle.id();
    ui_state.thumbnails.insert(id, handle);
    Some(tex_id)
}

fn draw_asset_browser(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    asset_manager: &mut AssetManager,
) {
    // Asset Browser Toolbar
    ui.horizontal(|ui| {
        if ui
            .add(egui::Button::new("+ Import").fill(theme::ACCENT_BLUE))
            .on_hover_text("Import an external PNG/JPG/GLB/glTF/RON/WGSL asset into assets/")
            .clicked()
        {
            ui_state.show_import_modal = true;
            ui_state.import_status = None;
        }
        ui.separator();
        if ui.button("assets/").clicked() {
            ui_state.set_asset_dir("assets");
        }
        if ui.button("projects/").clicked() {
            ui_state.set_asset_dir("projects");
        }
        if ui.button("Up").clicked() {
            if let Some(parent) = ui_state.asset_dir.parent() {
                if !parent.as_os_str().is_empty() {
                    let target = parent.to_path_buf();
                    ui_state.set_asset_dir(target);
                }
            }
        }
        if ui.button("Refresh").clicked() {
            asset_manager.scan_directory("assets");
            asset_manager.scan_directory("projects");
            ui_state.refresh_asset_entries();
        }

        ui.separator();
        ui.label(
            RichText::new(ui_state.asset_dir.to_string_lossy().as_ref())
                .color(theme::ACCENT_AMBER)
                .monospace(),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut ui_state.asset_search)
                    .hint_text("Search assets...")
                    .desired_width(140.0),
            );
            if ui
                .selectable_label(ui_state.asset_view_mode == AssetViewMode::List, "List")
                .clicked()
            {
                ui_state.asset_view_mode = AssetViewMode::List;
            }
            if ui
                .selectable_label(ui_state.asset_view_mode == AssetViewMode::Grid, "Grid")
                .clicked()
            {
                ui_state.asset_view_mode = AssetViewMode::Grid;
            }
            ui.separator();
            for (label, filter) in [
                ("Audio", AssetFilter::Audio),
                ("Shaders", AssetFilter::Shaders),
                ("Scenes", AssetFilter::Scenes),
                ("Textures", AssetFilter::Textures),
                ("Models", AssetFilter::Models),
                ("All", AssetFilter::All),
            ] {
                if ui
                    .selectable_label(ui_state.asset_filter == filter, label)
                    .clicked()
                {
                    ui_state.asset_filter = filter;
                }
            }
        });
    });

    ui.separator();

    let search = ui_state.asset_search.trim().to_ascii_lowercase();
    let filtered_entries: Vec<AssetEntry> = ui_state
        .asset_entries
        .iter()
        .filter(|entry| {
            if !search.is_empty() && !entry.name.to_ascii_lowercase().contains(&search) {
                return false;
            }
            entry.is_dir || matches_asset_filter(&entry.extension, ui_state.asset_filter)
        })
        .cloned()
        .collect();

    let mut next_dir: Option<PathBuf> = None;
    let total_w = ui.available_width();
    let show_preview = ui_state.selected_asset.is_some() && total_w > 540.0;
    let preview_w = if show_preview { 260.0 } else { 0.0 };
    let browser_w = (total_w - preview_w - if show_preview { 10.0 } else { 0.0 }).max(180.0);

    ui.horizontal_top(|ui| {
        // Left/Main Asset Browser Area
        ui.allocate_ui_with_layout(
            egui::vec2(browser_w, ui.available_height()),
            egui::Layout::top_down(egui::Align::LEFT),
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("asset_browser_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if filtered_entries.is_empty() {
                            ui.label(
                                RichText::new("No matching files in this directory.")
                                    .color(theme::TEXT_MUTED),
                            );
                            return;
                        }

                        match ui_state.asset_view_mode {
                            AssetViewMode::Grid => {
                                draw_asset_grid(
                                    ctx,
                                    ui,
                                    ui_state,
                                    asset_manager,
                                    &filtered_entries,
                                    &mut next_dir,
                                );
                            }
                            AssetViewMode::List => {
                                draw_asset_list(ui, ui_state, &filtered_entries, &mut next_dir);
                            }
                        }
                    });
            },
        );

        // Right Asset Preview & Metadata Pane
        if show_preview {
            ui.separator();
            ui.allocate_ui_with_layout(
                egui::vec2(preview_w, ui.available_height()),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    if let Some(selected_path) = ui_state.selected_asset.clone() {
                        draw_asset_preview_pane(ctx, ui, ui_state, asset_manager, &selected_path);
                    }
                },
            );
        }
    });

    if let Some(dir) = next_dir {
        ui_state.set_asset_dir(dir);
    }
}

fn draw_asset_grid(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    asset_manager: &mut AssetManager,
    entries: &[AssetEntry],
    next_dir: &mut Option<PathBuf>,
) {
    let card_w = 88.0_f32;
    let card_h = 92.0_f32;
    let spacing = 8.0_f32;
    let cols = ((ui.available_width() / (card_w + spacing)).floor() as usize).max(1);

    for row in entries.chunks(cols) {
        ui.horizontal(|ui| {
            for entry in row {
                let is_selected = ui_state.selected_asset.as_ref() == Some(&entry.path);
                let bg = if is_selected {
                    Color32::from_rgb(38, 56, 92)
                } else {
                    theme::BG_CONTROL
                };
                let stroke = if is_selected {
                    Stroke::new(1.5_f32, theme::ACCENT_BLUE)
                } else {
                    Stroke::new(1.0_f32, theme::BORDER_SUBTLE)
                };

                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(card_w, card_h), egui::Sense::click_and_drag());
                ui.painter()
                    .rect(rect, CornerRadius::same(5), bg, stroke, egui::StrokeKind::Inside);

                let thumb_rect = Rect::from_center_size(
                    Pos2::new(rect.center().x, rect.min.y + 34.0),
                    egui::vec2(52.0, 52.0),
                );

                if entry.is_dir {
                    ui.painter().rect_filled(
                        thumb_rect.shrink(4.0),
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(245, 158, 11, 36),
                    );
                    ui.painter().text(
                        thumb_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "DIR",
                        egui::FontId::monospace(14.0),
                        theme::ACCENT_AMBER,
                    );
                } else if matches!(entry.extension.as_str(), "png" | "jpg" | "jpeg") {
                    if let Some(tex_id) = ensure_thumbnail(ctx, ui_state, asset_manager, &entry.path)
                    {
                        ui.painter().rect_filled(
                            thumb_rect,
                            CornerRadius::same(3),
                            Color32::from_rgb(18, 20, 26),
                        );
                        ui.painter().image(
                            tex_id,
                            thumb_rect.shrink(2.0),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                } else {
                    let (tag, color) = badge_for_ext(&entry.extension);
                    ui.painter().rect_filled(
                        thumb_rect.shrink(4.0),
                        CornerRadius::same(4),
                        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 32),
                    );
                    ui.painter().text(
                        thumb_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        tag,
                        egui::FontId::monospace(13.0),
                        color,
                    );
                }

                // Truncated filename at bottom of card
                let display_name = if entry.name.len() > 11 {
                    format!("{}..", &entry.name[..9])
                } else {
                    entry.name.clone()
                };
                ui.painter().text(
                    Pos2::new(rect.center().x, rect.max.y - 14.0),
                    egui::Align2::CENTER_CENTER,
                    display_name,
                    egui::FontId::proportional(11.0),
                    theme::TEXT_PRIMARY,
                );

                if response.clicked() {
                    if entry.is_dir {
                        *next_dir = Some(entry.path.clone());
                    } else {
                        ui_state.selected_asset = Some(entry.path.clone());
                    }
                }
                if response.double_clicked() && !entry.is_dir {
                    match entry.extension.as_str() {
                        "glb" | "gltf" => {
                            ui_state.push_action(EditorAction::SpawnGlbModelAt {
                                path: entry.path.clone(),
                                position: Vec3::new(0.0, 0.0, 1.5),
                            });
                        }
                        "png" | "jpg" | "jpeg" => {
                            ui_state.push_action(EditorAction::SpawnSpriteFromTexture {
                                path: entry.path.clone(),
                                position: Vec2::ZERO,
                            });
                        }
                        "ron" => {
                            ui_state.push_action(EditorAction::LoadScenePath(entry.path.clone()));
                        }
                        _ => {}
                    }
                }
                if !entry.is_dir
                    && response.drag_started()
                    && matches!(
                        entry.extension.as_str(),
                        "glb" | "gltf" | "png" | "jpg" | "jpeg" | "ron"
                    )
                {
                    ui_state.dragging_asset = Some(entry.path.clone());
                }
                response.on_hover_text(format!(
                    "{}\n{}",
                    entry.name,
                    if entry.is_dir {
                        "Click to open folder".to_owned()
                    } else {
                        format!(
                            "{} — Click to preview | Drag into Viewport",
                            format_bytes(entry.size_bytes)
                        )
                    }
                ));
            }
        });
        ui.add_space(4.0);
    }
}

fn draw_asset_list(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    entries: &[AssetEntry],
    next_dir: &mut Option<PathBuf>,
) {
    egui::Grid::new("asset_browser_grid")
        .num_columns(4)
        .striped(true)
        .min_col_width(72.0)
        .show(ui, |ui| {
            for entry in entries {
                let (badge, badge_color) = if entry.is_dir {
                    ("[DIR]", theme::ACCENT_AMBER)
                } else {
                    badge_for_ext(&entry.extension)
                };
                ui.colored_label(badge_color, badge);

                if entry.is_dir {
                    if ui.button(&entry.name).clicked() {
                        *next_dir = Some(entry.path.clone());
                    }
                    ui.label(RichText::new("Folder").color(theme::TEXT_MUTED));
                    ui.label("");
                } else {
                    let is_selected = ui_state.selected_asset.as_ref() == Some(&entry.path);
                    let resp = ui
                        .add(egui::SelectableLabel::new(is_selected, &entry.name))
                        .interact(egui::Sense::drag());
                    if resp.clicked() {
                        ui_state.selected_asset = Some(entry.path.clone());
                    }
                    if resp.drag_started()
                        && matches!(
                            entry.extension.as_str(),
                            "glb" | "gltf" | "png" | "jpg" | "jpeg" | "ron"
                        )
                    {
                        ui_state.dragging_asset = Some(entry.path.clone());
                    }
                    ui.label(RichText::new(format_bytes(entry.size_bytes)).color(theme::TEXT_MUTED));
                    match entry.extension.as_str() {
                        "glb" | "gltf" => {
                            if ui.small_button("Spawn 3D").clicked() {
                                ui_state.push_action(EditorAction::SpawnGlbModelAt {
                                    path: entry.path.clone(),
                                    position: Vec3::new(0.0, 0.0, 1.5),
                                });
                            }
                        }
                        "png" | "jpg" | "jpeg" => {
                            if ui.small_button("Spawn 2D").clicked() {
                                ui_state.push_action(EditorAction::SpawnSpriteFromTexture {
                                    path: entry.path.clone(),
                                    position: Vec2::ZERO,
                                });
                            }
                        }
                        "ron" => {
                            if ui.small_button("Load").clicked() {
                                ui_state.push_action(EditorAction::LoadScenePath(entry.path.clone()));
                            }
                        }
                        "wav" | "ogg" | "mp3" | "flac" => {
                            if ui.small_button("Play").clicked() {
                                ui_state.push_action(EditorAction::PlayAudioFile {
                                    path: entry.path.clone(),
                                    volume: ui_state.preview_audio_volume,
                                    looping: false,
                                });
                            }
                        }
                        _ => {
                            ui.label("");
                        }
                    }
                }
                ui.end_row();
            }
        });
}

fn draw_asset_preview_pane(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    asset_manager: &mut AssetManager,
    path: &Path,
) {
    let asset_ref = asset_manager.register_path(path);
    let is_cached = asset_manager.is_cached(asset_ref.id);

    ui.horizontal(|ui| {
        ui.label(RichText::new("ASSET PREVIEW").strong().color(theme::TEXT_MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (lbl, col) = if is_cached {
                ("CACHED", theme::ACCENT_GREEN)
            } else {
                ("DISK", theme::TEXT_MUTED)
            };
            ui.colored_label(col, RichText::new(lbl).small().monospace());
        });
    });

    let name = path
        .file_name()
        .map_or("Asset", |n| n.to_str().unwrap_or("Asset"));
    ui.label(RichText::new(name).strong());
    ui.label(
        RichText::new(format!("{} | {}", asset_ref.kind.label(), asset_ref.id))
            .color(theme::TEXT_MUTED)
            .monospace()
            .small(),
    );

    ui.add_space(4.0);

    match asset_ref.kind {
        AssetKind::Texture => {
            if let Some(tex_id) = ensure_thumbnail(ctx, ui_state, asset_manager, path) {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(88.0, 88.0), egui::Sense::hover());
                ui.painter().rect(
                    rect,
                    CornerRadius::same(4),
                    Color32::from_rgb(16, 18, 24),
                    Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
                    egui::StrokeKind::Inside,
                );
                ui.painter().image(
                    tex_id,
                    rect.shrink(4.0),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            if let Some(meta) = asset_manager.metadata(asset_ref.id) {
                if let Some((w, h)) = meta.image_dimensions {
                    ui.label(
                        RichText::new(format!("Resolution: {w} x {h} px (RGBA8)"))
                            .small()
                            .color(theme::TEXT_MUTED),
                    );
                }
            }
            if ui.small_button("Spawn 2D Sprite").clicked() {
                ui_state.push_action(EditorAction::SpawnSpriteFromTexture {
                    path: path.to_path_buf(),
                    position: Vec2::ZERO,
                });
            }
        }
        AssetKind::Model3D => {
            let model_opt = asset_manager.load_model(path).ok();
            if let Some(model) = model_opt {
                draw_model_turntable_preview(ctx, ui, &model);
                let verts: usize = model.meshes.iter().map(|m| m.vertices.len()).sum();
                let tris: usize = model.meshes.iter().map(|m| m.indices.len() / 3).sum();
                ui.label(
                    RichText::new(format!(
                        "Meshes: {} | Verts: {} | Tris: {} | Mats: {}",
                        model.meshes.len(),
                        verts,
                        tris,
                        model.materials.len()
                    ))
                    .small()
                    .color(theme::TEXT_MUTED),
                );
            }
            if ui.small_button("Spawn in 3D Scene").clicked() {
                ui_state.push_action(EditorAction::SpawnGlbModelAt {
                    path: path.to_path_buf(),
                    position: Vec3::new(0.0, 0.0, 1.5),
                });
            }
        }
        AssetKind::Scene => {
            if let Some(meta) = asset_manager.metadata(asset_ref.id) {
                ui.label(
                    RichText::new(format!("Scene Size: {}", format_bytes(meta.size_bytes)))
                        .small()
                        .color(theme::TEXT_MUTED),
                );
            }
            if ui.small_button("Load Scene").clicked() {
                ui_state.push_action(EditorAction::LoadScenePath(path.to_path_buf()));
            }
        }
        AssetKind::Shader => {
            if let Ok(src) = std::fs::read_to_string(path) {
                let line_count = src.lines().count();
                ui.label(
                    RichText::new(format!("WGSL Shader ({line_count} lines)"))
                        .small()
                        .color(theme::TEXT_MUTED),
                );
                let snippet: String = src.lines().take(3).collect::<Vec<_>>().join("\n");
                ui.label(RichText::new(snippet).monospace().small());
            }
        }
        AssetKind::Audio => {
            if let Some(meta) = asset_manager.metadata(asset_ref.id) {
                ui.label(
                    RichText::new(format!("Audio File ({})", format_bytes(meta.size_bytes)))
                        .small()
                        .color(theme::TEXT_MUTED),
                );
            }
            ui.add(
                egui::Slider::new(&mut ui_state.preview_audio_volume, 0.0..=1.0).text("Vol"),
            );
            ui.checkbox(&mut ui_state.preview_audio_loop, "Loop");
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new("Play").fill(Color32::from_rgb(24, 130, 68)))
                    .clicked()
                {
                    ui_state.push_action(EditorAction::PlayAudioFile {
                        path: path.to_path_buf(),
                        volume: ui_state.preview_audio_volume,
                        looping: ui_state.preview_audio_loop,
                    });
                }
                if ui.button("Stop All").clicked() {
                    ui_state.push_action(EditorAction::StopAllAudio);
                }
            });
        }
        _ => {
            if let Some(meta) = asset_manager.metadata(asset_ref.id) {
                ui.label(
                    RichText::new(format!("Size: {}", format_bytes(meta.size_bytes)))
                        .small()
                        .color(theme::TEXT_MUTED),
                );
            }
        }
    }
}

/// Renders a live rotating orthographic wireframe preview of an imported 3D model
/// right inside the Asset Browser preview pane.
fn draw_model_turntable_preview(ctx: &egui::Context, ui: &mut egui::Ui, model: &ModelData) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(124.0, 82.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect(
        rect,
        CornerRadius::same(4),
        Color32::from_rgb(16, 18, 24),
        Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );

    let Some(mesh) = model.meshes.first() else {
        return;
    };
    if mesh.vertices.is_empty() {
        return;
    }

    // Compute bounding box center & max radius to normalize preview framing
    let mut min_p = Vec3::splat(f32::INFINITY);
    let mut max_p = Vec3::splat(f32::NEG_INFINITY);
    for v in &mesh.vertices {
        let p = Vec3::from_array(v.position);
        min_p = min_p.min(p);
        max_p = max_p.max(p);
    }
    let center = (min_p + max_p) * 0.5;
    let extent = (max_p - min_p).length().max(0.1);
    let scale = (rect.height() * 0.68) / extent;

    let yaw = (ctx.input(|i| i.time) as f32) * 0.9;
    let pitch = 0.35_f32;
    let rot = rustforge_core::Quat::from_rotation_x(pitch) * rustforge_core::Quat::from_rotation_y(yaw);

    let project = |pos: [f32; 3]| -> Pos2 {
        let p = rot * (Vec3::from_array(pos) - center);
        Pos2::new(rect.center().x + p.x * scale, rect.center().y - p.y * scale)
    };

    let wire_stroke = Stroke::new(1.2_f32, theme::ACCENT_AMBER);
    for tri in mesh.indices.chunks_exact(3).take(120) {
        let (Some(a), Some(b), Some(c)) = (
            mesh.vertices.get(tri[0] as usize),
            mesh.vertices.get(tri[1] as usize),
            mesh.vertices.get(tri[2] as usize),
        ) else {
            continue;
        };
        let pa = project(a.position);
        let pb = project(b.position);
        let pc = project(c.position);
        painter.line_segment([pa, pb], wire_stroke);
        painter.line_segment([pb, pc], wire_stroke);
        painter.line_segment([pc, pa], wire_stroke);
    }
}

/// Draws the Asset Importer modal dialog opened from `+ Import` or `File -> Import Asset...`.
pub fn draw_import_modal(ctx: &egui::Context, ui_state: &mut EditorUiState) {
    if !ui_state.show_import_modal {
        return;
    }

    let mut open = ui_state.show_import_modal;
    egui::Window::new("Import Asset")
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(
                "Enter a source path (.png, .jpg, .glb, .gltf, .ron, .wgsl) to validate and import into assets/:",
            );
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::singleline(&mut ui_state.import_source_path)
                    .hint_text(r"C:\path\to\model.glb or sprite.png")
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let can_import = !ui_state.import_source_path.trim().is_empty();
                if ui
                    .add_enabled(can_import, egui::Button::new("Import into assets/").fill(theme::ACCENT_BLUE))
                    .clicked()
                {
                    let trimmed = ui_state.import_source_path.trim().trim_matches('"');
                    ui_state.push_action(EditorAction::ImportAssetFile(PathBuf::from(trimmed)));
                }
                ui.separator();
                if ui.button("Generate Checker Texture").clicked() {
                    ui_state.push_action(EditorAction::GenerateSampleTexture(
                        "forge_checker.png".to_owned(),
                    ));
                }
            });

            if let Some((ok, msg)) = &ui_state.import_status {
                ui.add_space(6.0);
                egui::Frame::NONE
                    .fill(if *ok {
                        Color32::from_rgba_unmultiplied(22, 101, 52, 80)
                    } else {
                        Color32::from_rgba_unmultiplied(153, 27, 27, 80)
                    })
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(Margin::symmetric(8, 5))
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
        });
    ui_state.show_import_modal = open;
}

fn draw_console(ui: &mut egui::Ui, ui_state: &mut EditorUiState) {
    ui.horizontal(|ui| {
        if ui.button("Clear").clicked() {
            clear_console_logs();
        }
        ui.separator();
        ui.checkbox(&mut ui_state.console_show_error, "Error");
        ui.checkbox(&mut ui_state.console_show_warn, "Warn");
        ui.checkbox(&mut ui_state.console_show_info, "Info");
        ui.checkbox(&mut ui_state.console_show_debug, "Debug");
        ui.separator();
        ui.checkbox(&mut ui_state.console_auto_scroll, "Auto-scroll");

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut ui_state.console_search)
                    .hint_text("Filter logs...")
                    .desired_width(180.0),
            );
        });
    });
    ui.separator();

    let entries = console_logs();
    let search = ui_state.console_search.trim().to_ascii_lowercase();

    egui::ScrollArea::vertical()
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

                let color = match entry.level {
                    ConsoleLogLevel::Error => theme::ACCENT_RED,
                    ConsoleLogLevel::Warn => theme::ACCENT_AMBER,
                    ConsoleLogLevel::Info => theme::ACCENT_BLUE,
                    ConsoleLogLevel::Debug | ConsoleLogLevel::Trace => theme::TEXT_MUTED,
                };

                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("[{}]", entry.level.tag()))
                            .color(color)
                            .monospace()
                            .strong(),
                    );
                    ui.label(
                        RichText::new(&entry.target)
                            .color(theme::TEXT_MUTED)
                            .monospace()
                            .small(),
                    );
                    ui.label(RichText::new(&entry.message).monospace());
                });
            }
        });
}

fn badge_for_ext(ext: &str) -> (&'static str, Color32) {
    match ext {
        "glb" | "gltf" => ("3D", theme::ACCENT_BLUE),
        "png" | "jpg" | "jpeg" => ("TEX", theme::ACCENT_GREEN),
        "ron" | "json" => ("SCN", Color32::from_rgb(192, 132, 252)),
        "wgsl" => ("SHD", Color32::from_rgb(244, 114, 182)),
        "wav" | "ogg" | "mp3" | "flac" => ("AUD", theme::ACCENT_AMBER),
        _ => ("FILE", theme::TEXT_MUTED),
    }
}

fn matches_asset_filter(ext: &str, filter: AssetFilter) -> bool {
    match filter {
        AssetFilter::All => true,
        AssetFilter::Models => matches!(ext, "glb" | "gltf"),
        AssetFilter::Textures => matches!(ext, "png" | "jpg" | "jpeg"),
        AssetFilter::Scenes => matches!(ext, "ron" | "json"),
        AssetFilter::Shaders => ext == "wgsl",
        AssetFilter::Audio => matches!(ext, "wav" | "ogg" | "mp3" | "flac"),
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
