//! Unity-style **Project** panel with a left directory tree, clickable breadcrumb navigation,
//! cached thumbnail grid/list, drag-and-drop into Scene Viewport, resizable Asset Preview pane,
//! and native File Explorer Import modal.

use std::path::{Path, PathBuf};

use egui::{Color32, ColorImage, CornerRadius, Margin, Pos2, Rect, RichText, Stroke, TextureOptions};
use rustforge_assets::{AssetId, AssetKind, AssetManager, ModelData};
use rustforge_core::{Vec2, Vec3};
use rustforge_project::Project;

use crate::ui::icons::{EditorIcon, draw_icon, paint_icon_in_rect};
use crate::ui::theme;
use crate::ui::{AssetEntry, AssetFilter, AssetViewMode, EditorAction, EditorUiState};

/// Draws the Unity-style Project panel contents inside a dockable tab.
pub fn draw_project_panel(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    asset_manager: &mut AssetManager,
    project: &Project,
) {
    let mut next_dir: Option<PathBuf> = None;

    // Top Header: Breadcrumb Navigation + Actions
    ui.horizontal_wrapped(|ui| {
        if ui
            .add(
                egui::Button::new(RichText::new("+ Import").color(Color32::WHITE))
                    .fill(theme::ACCENT_BLUE),
            )
            .on_hover_text("Open File Explorer to import assets into assets/")
            .clicked()
        {
            ui_state.show_import_modal = true;
            ui_state.import_status = None;
        }
        if ui.button("Refresh").clicked() {
            asset_manager.scan_directory("assets");
            asset_manager.scan_directory(&project.root_dir);
            ui_state.refresh_asset_entries();
        }
        if ui.button("Clear Cache").clicked() {
            ui_state.push_action(EditorAction::ClearAssetCache);
        }

        ui.separator();

        // Clickable Breadcrumb bar (e.g., `assets` > `audio`)
        let norm_path = ui_state.asset_dir.to_string_lossy().replace('\\', "/");
        let segments: Vec<&str> = norm_path.split('/').filter(|s| !s.is_empty()).collect();
        let mut accum = PathBuf::new();
        for (idx, seg) in segments.iter().enumerate() {
            if idx > 0 {
                ui.label(RichText::new(">").color(theme::TEXT_MUTED).small());
            }
            accum.push(seg);
            let is_last = idx + 1 == segments.len();
            let text = if is_last {
                RichText::new(*seg).color(theme::TEXT_PRIMARY).strong()
            } else {
                RichText::new(*seg).color(theme::TEXT_MUTED)
            };
            if ui.add(egui::Button::new(text).frame(false)).clicked() && !is_last {
                next_dir = Some(accum.clone());
            }
        }
    });

    // Row 2: Type Filters, View Mode & Search
    ui.horizontal_wrapped(|ui| {
        for (label, filter) in [
            ("All", AssetFilter::All),
            ("Models", AssetFilter::Models),
            ("Textures", AssetFilter::Textures),
            ("Scenes", AssetFilter::Scenes),
            ("Shaders", AssetFilter::Shaders),
            ("Audio", AssetFilter::Audio),
        ] {
            if ui
                .selectable_label(ui_state.asset_filter == filter, label)
                .clicked()
            {
                ui_state.asset_filter = filter;
            }
        }
        ui.separator();
        if ui
            .selectable_label(ui_state.asset_view_mode == AssetViewMode::Grid, "Grid")
            .clicked()
        {
            ui_state.asset_view_mode = AssetViewMode::Grid;
        }
        if ui
            .selectable_label(ui_state.asset_view_mode == AssetViewMode::List, "List")
            .clicked()
        {
            ui_state.asset_view_mode = AssetViewMode::List;
        }
        ui.separator();
        let search_w = ui.available_width().clamp(110.0, 190.0);
        ui.add(
            egui::TextEdit::singleline(&mut ui_state.asset_search)
                .hint_text("Search assets...")
                .desired_width(search_w),
        );
    });

    ui.separator();

    let total_w = ui.available_width();
    let show_tree = total_w > 340.0;
    let show_preview = ui_state.selected_asset.is_some() && total_w > 540.0;

    // Left Pane: Folder Tree (Unity-style)
    if show_tree {
        let tree_default = (total_w * 0.22).clamp(135.0, 210.0);
        egui::SidePanel::left("project_folder_tree_inner")
            .resizable(true)
            .default_width(tree_default)
            .width_range(120.0..=280.0)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(6, 4)),
            )
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("project_folder_tree_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let active_dir = ui_state.asset_dir.clone();
                        draw_folder_tree_root(
                            ui,
                            &project.root_dir,
                            &project.manifest.name,
                            &active_dir,
                            &mut ui_state.folder_tree_cache,
                            &mut next_dir,
                        );
                        draw_folder_tree_root(
                            ui,
                            Path::new("assets"),
                            "Engine Assets",
                            &active_dir,
                            &mut ui_state.folder_tree_cache,
                            &mut next_dir,
                        );
                        draw_folder_tree_root(
                            ui,
                            Path::new("projects"),
                            "All Projects",
                            &active_dir,
                            &mut ui_state.folder_tree_cache,
                            &mut next_dir,
                        );
                    });
            });
    }

    // Right Pane: Resizable Asset Preview
    if show_preview {
        let max_preview = (total_w * 0.38).clamp(200.0, 310.0);
        let default_preview = 240.0_f32.min(max_preview);
        egui::SidePanel::right("asset_preview_inner")
            .resizable(true)
            .default_width(default_preview)
            .width_range(190.0..=max_preview)
            .frame(
                egui::Frame::NONE
                    .fill(theme::BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, theme::BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(10, 6)),
            )
            .show_inside(ui, |ui| {
                if let Some(selected_path) = ui_state.selected_asset.clone() {
                    egui::ScrollArea::vertical()
                        .id_salt("asset_preview_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            draw_asset_preview_pane(
                                ctx,
                                ui,
                                ui_state,
                                asset_manager,
                                &selected_path,
                            );
                        });
                }
            });
    }

    // Center Pane: Filtered Folder Contents (Grid or List)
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

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.inner_margin(Margin::symmetric(6, 4)))
        .show_inside(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("asset_browser_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if filtered_entries.is_empty() {
                        ui.label(
                            RichText::new("No matching files in this folder.")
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
                                project,
                                &filtered_entries,
                                &mut next_dir,
                            );
                        }
                        AssetViewMode::List => {
                            draw_asset_list(
                                ui,
                                ui_state,
                                project,
                                &filtered_entries,
                                &mut next_dir,
                            );
                        }
                    }
                });
        });

    if let Some(dir) = next_dir {
        ui_state.set_asset_dir(dir);
    }
}

fn draw_folder_tree_root(
    ui: &mut egui::Ui,
    dir: &Path,
    display_label: &str,
    active_dir: &Path,
    cache: &mut std::collections::HashMap<PathBuf, Vec<PathBuf>>,
    next_dir: &mut Option<PathBuf>,
) {
    let subdirs = if let Some(cached) = cache.get(dir) {
        cached.clone()
    } else {
        if !dir.is_dir() {
            return;
        }
        let scanned = list_subdirs(dir);
        cache.insert(dir.to_path_buf(), scanned.clone());
        scanned
    };
    let active_norm = normalize_slashes(active_dir);
    let this_norm = normalize_slashes(dir);
    let is_selected = active_norm == this_norm;

    if subdirs.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            let col = if is_selected {
                Color32::WHITE
            } else {
                theme::TEXT_MUTED
            };
            draw_icon(ui, EditorIcon::Folder, 13.0, col);
            if ui.selectable_label(is_selected, display_label).clicked() {
                *next_dir = Some(dir.to_path_buf());
            }
        });
    } else {
        let default_open = active_norm.starts_with(&this_norm) || display_label == "Engine Assets";
        egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            ui.make_persistent_id(("proj_tree", &this_norm)),
            default_open,
        )
        .show_header(ui, |ui| {
            ui.horizontal(|ui| {
                let col = if is_selected {
                    Color32::WHITE
                } else {
                    theme::TEXT_MUTED
                };
                draw_icon(
                    ui,
                    if is_selected {
                        EditorIcon::FolderOpen
                    } else {
                        EditorIcon::Folder
                    },
                    13.0,
                    col,
                );
                if ui.selectable_label(is_selected, display_label).clicked() {
                    *next_dir = Some(dir.to_path_buf());
                }
            });
        })
        .body(|ui| {
            for sub in subdirs {
                let name = sub
                    .file_name()
                    .map_or_else(|| "folder".to_owned(), |n| n.to_string_lossy().into_owned());
                draw_folder_tree_root(ui, &sub, &name, active_dir, cache, next_dir);
            }
        });
    }
}

fn list_subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| !n.starts_with('.') && n != "builds")
        })
        .collect();
    dirs.sort();
    dirs
}

fn normalize_slashes(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    s.trim_start_matches("./").trim_end_matches('/').to_owned()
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

fn draw_asset_grid(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    asset_manager: &mut AssetManager,
    project: &Project,
    entries: &[AssetEntry],
    next_dir: &mut Option<PathBuf>,
) {
    let card_w = 84.0_f32;
    let card_h = 84.0_f32;
    let spacing = 6.0_f32;
    let cols = ((ui.available_width() / (card_w + spacing)).floor() as usize).max(1);

    for row in entries.chunks(cols) {
        ui.horizontal(|ui| {
            for entry in row {
                let is_selected = ui_state.selected_asset.as_ref() == Some(&entry.path);
                let bg = if is_selected {
                    theme::ACCENT_BLUE
                } else {
                    theme::BG_CONTROL
                };
                let stroke = if is_selected {
                    Stroke::new(1.0_f32, Color32::WHITE)
                } else {
                    Stroke::new(1.0_f32, theme::BORDER_SUBTLE)
                };

                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(card_w, card_h), egui::Sense::click_and_drag());
                ui.painter()
                    .rect(rect, CornerRadius::same(3), bg, stroke, egui::StrokeKind::Inside);

                let thumb_rect = Rect::from_center_size(
                    Pos2::new(rect.center().x, rect.min.y + 30.0),
                    egui::vec2(44.0, 44.0),
                );

                let icon_color = if is_selected {
                    Color32::WHITE
                } else {
                    theme::TEXT_PRIMARY
                };

                if entry.is_dir {
                    paint_icon_in_rect(ui.painter(), thumb_rect.shrink(6.0), EditorIcon::Folder, icon_color);
                } else if matches!(entry.extension.as_str(), "png" | "jpg" | "jpeg") {
                    if let Some(tex_id) = ensure_thumbnail(ctx, ui_state, asset_manager, &entry.path)
                    {
                        ui.painter().rect_filled(
                            thumb_rect,
                            CornerRadius::same(2),
                            theme::BG_BASE,
                        );
                        ui.painter().image(
                            tex_id,
                            thumb_rect.shrink(2.0),
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    }
                } else {
                    let icon = icon_for_ext(&entry.extension);
                    paint_icon_in_rect(ui.painter(), thumb_rect.shrink(7.0), icon, icon_color);
                }

                let display_name = if entry.name.len() > 11 {
                    format!("{}..", &entry.name[..9])
                } else {
                    entry.name.clone()
                };
                ui.painter().text(
                    Pos2::new(rect.center().x, rect.max.y - 13.0),
                    egui::Align2::CENTER_CENTER,
                    display_name,
                    egui::FontId::proportional(11.0),
                    if is_selected {
                        Color32::WHITE
                    } else {
                        theme::TEXT_PRIMARY
                    },
                );

                if response.clicked() {
                    if entry.is_dir {
                        *next_dir = Some(entry.path.clone());
                    } else {
                        ui_state.selected_asset = Some(entry.path.clone());
                    }
                }
                if response.double_clicked() && !entry.is_dir {
                    trigger_asset_open(ui_state, project, entry);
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
                            "{} — Click to preview | Drag into Scene",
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
    project: &Project,
    entries: &[AssetEntry],
    next_dir: &mut Option<PathBuf>,
) {
    egui::Grid::new("asset_browser_list_grid")
        .num_columns(4)
        .striped(true)
        .min_col_width(24.0)
        .show(ui, |ui| {
            for entry in entries {
                let icon = if entry.is_dir {
                    EditorIcon::Folder
                } else {
                    icon_for_ext(&entry.extension)
                };
                draw_icon(ui, icon, 14.0, theme::TEXT_MUTED);

                if entry.is_dir {
                    if ui.selectable_label(false, &entry.name).clicked() {
                        *next_dir = Some(entry.path.clone());
                    }
                    ui.label(RichText::new("Folder").color(theme::TEXT_MUTED).small());
                    ui.label("");
                } else {
                    let is_selected = ui_state.selected_asset.as_ref() == Some(&entry.path);
                    let resp = ui
                        .add(egui::SelectableLabel::new(is_selected, &entry.name))
                        .interact(egui::Sense::drag());
                    if resp.clicked() {
                        ui_state.selected_asset = Some(entry.path.clone());
                    }
                    if resp.double_clicked() {
                        trigger_asset_open(ui_state, project, entry);
                    }
                    if resp.drag_started()
                        && matches!(
                            entry.extension.as_str(),
                            "glb" | "gltf" | "png" | "jpg" | "jpeg" | "ron"
                        )
                    {
                        ui_state.dragging_asset = Some(entry.path.clone());
                    }

                    ui.label(
                        RichText::new(format_bytes(entry.size_bytes))
                            .color(theme::TEXT_MUTED)
                            .small(),
                    );
                    if ui.small_button("Open").clicked() {
                        trigger_asset_open(ui_state, project, entry);
                    }
                }
                ui.end_row();
            }
        });
}

fn trigger_asset_open(ui_state: &mut EditorUiState, project: &Project, entry: &AssetEntry) {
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
            if !entry.name.eq_ignore_ascii_case("rustforge.ron") {
                ui_state.push_action(EditorAction::LoadScenePath(entry.path.clone()));
            }
        }
        "wav" | "ogg" | "mp3" | "flac" => {
            ui_state.push_action(EditorAction::PlayAudioFile {
                path: entry.path.clone(),
                volume: ui_state.preview_audio_volume,
                looping: false,
            });
        }
        "rf" => {
            let rel = entry
                .path
                .strip_prefix(&project.root_dir)
                .map_or_else(
                    |_| entry.path.to_string_lossy().replace('\\', "/"),
                    |p| p.to_string_lossy().replace('\\', "/"),
                );
            ui_state.push_action(EditorAction::OpenScriptInEditor(rel));
        }
        _ => {}
    }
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
                ("DISK", theme::TEXT_PRIMARY)
            };
            ui.add_space(4.0);
            ui.label(RichText::new(lbl).color(col).small().monospace());
        });
    });

    let name = path
        .file_name()
        .map_or("Asset", |n| n.to_str().unwrap_or("Asset"));
    ui.add(egui::Label::new(RichText::new(name).strong()).truncate());
    ui.add(
        egui::Label::new(
            RichText::new(format!("{} | {}", asset_ref.kind.label(), asset_ref.id))
                .color(theme::TEXT_MUTED)
                .monospace()
                .small(),
        )
        .truncate(),
    );

    ui.add_space(4.0);

    match asset_ref.kind {
        AssetKind::Texture => {
            if let Some(tex_id) = ensure_thumbnail(ctx, ui_state, asset_manager, path) {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(84.0, 84.0), egui::Sense::hover());
                ui.painter().rect(
                    rect,
                    CornerRadius::same(theme::RADIUS_MD),
                    theme::BG_BASE,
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
                        RichText::new(format!("Resolution: {w} x {h} px"))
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
            if let Ok(model) = asset_manager.load_model(path) {
                draw_model_turntable_preview(ctx, ui, &model);
                let verts: usize = model.meshes.iter().map(|m| m.vertices.len()).sum();
                let tris: usize = model.meshes.iter().map(|m| m.indices.len() / 3).sum();
                ui.label(
                    RichText::new(format!(
                        "Meshes: {} | Verts: {} | Tris: {}",
                        model.meshes.len(),
                        verts,
                        tris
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
                    RichText::new(format!("Size: {}", format_bytes(meta.size_bytes)))
                        .small()
                        .color(theme::TEXT_MUTED),
                );
            }
            if ui.small_button("Load Scene").clicked() {
                ui_state.push_action(EditorAction::LoadScenePath(path.to_path_buf()));
            }
        }
        AssetKind::Shader => {
            let lines = *ui_state
                .shader_line_count_cache
                .entry(path.to_path_buf())
                .or_insert_with(|| {
                    std::fs::read_to_string(path)
                        .map_or(0, |src| src.lines().count())
                });
            if lines > 0 {
                ui.label(
                    RichText::new(format!("WGSL ({lines} lines)"))
                        .small()
                        .color(theme::TEXT_MUTED),
                );
            }
        }
        AssetKind::Audio => {
            if let Some(meta) = asset_manager.metadata(asset_ref.id) {
                ui.label(
                    RichText::new(format!("Audio ({})", format_bytes(meta.size_bytes)))
                        .small()
                        .color(theme::TEXT_MUTED),
                );
            }
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Play").color(Color32::WHITE))
                            .fill(theme::ACCENT_BLUE),
                    )
                    .clicked()
                {
                    ui_state.push_action(EditorAction::PlayAudioFile {
                        path: path.to_path_buf(),
                        volume: ui_state.preview_audio_volume,
                        looping: ui_state.preview_audio_loop,
                    });
                }
                if ui.small_button("Stop").clicked() {
                    ui_state.push_action(EditorAction::StopAllAudio);
                }
                ui.checkbox(&mut ui_state.preview_audio_loop, "Loop");
            });
            ui.add(
                egui::Slider::new(&mut ui_state.preview_audio_volume, 0.0..=1.0).text("Vol"),
            );
        }
        AssetKind::Unknown => {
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

fn draw_model_turntable_preview(ctx: &egui::Context, ui: &mut egui::Ui, model: &ModelData) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 74.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(theme::RADIUS_MD),
        theme::BG_BASE,
        Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
        egui::StrokeKind::Inside,
    );
    let Some(mesh) = model.meshes.first() else {
        return;
    };
    if mesh.vertices.is_empty() {
        return;
    }

    let mut min_p = Vec3::splat(f32::INFINITY);
    let mut max_p = Vec3::splat(f32::NEG_INFINITY);
    for v in &mesh.vertices {
        let p = Vec3::from_array(v.position);
        min_p = min_p.min(p);
        max_p = max_p.max(p);
    }
    let center = (min_p + max_p) * 0.5;
    let extent = (max_p - min_p).length().max(0.01);
    let scale = (rect.height().min(rect.width()) * 0.72) / extent;
    let yaw = (ctx.input(|i| i.time) as f32 * 0.9) % std::f32::consts::TAU;
    let (sin_y, cos_y) = yaw.sin_cos();

    let project = |raw: [f32; 3]| -> Pos2 {
        let p = Vec3::from_array(raw) - center;
        let rx = p.x * cos_y + p.z * sin_y;
        let rz = -p.x * sin_y + p.z * cos_y;
        let ry = p.y * 0.92 - rz * 0.35;
        Pos2::new(rect.center().x + rx * scale, rect.center().y - ry * scale)
    };

    let wire_stroke = Stroke::new(1.1_f32, theme::ACCENT_BLUE);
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
        .default_width(470.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(
                "Choose a file from File Explorer (.png, .jpg, .glb, .gltf, .wav, .ogg, .mp3, .ron, .wgsl) to import into assets/:",
            );
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                let busy = ui_state.file_picker_active;
                let pick_label = if busy {
                    "Opening File Explorer..."
                } else {
                    "Choose File..."
                };
                if ui
                    .add_enabled(
                        !busy,
                        egui::Button::new(RichText::new(pick_label).color(Color32::WHITE).strong())
                            .min_size(egui::vec2(145.0, 28.0))
                            .fill(theme::ACCENT_BLUE),
                    )
                    .clicked()
                {
                    ui_state.push_action(EditorAction::OpenNativeFilePicker);
                }

                ui.add_space(6.0);
                if ui
                    .add(
                        egui::Button::new("Generate Checker Texture")
                            .min_size(egui::vec2(165.0, 28.0)),
                    )
                    .clicked()
                {
                    ui_state.push_action(EditorAction::GenerateSampleTexture(
                        "forge_checker.png".to_owned(),
                    ));
                }
            });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            ui.label(
                RichText::new("Or paste/edit file path manually:")
                    .color(theme::TEXT_MUTED)
                    .small(),
            );
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut ui_state.import_source_path)
                        .hint_text(r"C:\path\to\model.glb or sprite.png")
                        .desired_width(330.0),
                );
                let can_import = !ui_state.import_source_path.trim().is_empty();
                if ui
                    .add_enabled(
                        can_import,
                        egui::Button::new(RichText::new("Import").color(Color32::WHITE))
                            .fill(theme::ACCENT_BLUE),
                    )
                    .clicked()
                {
                    let trimmed = ui_state.import_source_path.trim().trim_matches('"');
                    ui_state.push_action(EditorAction::ImportAssetFile(PathBuf::from(trimmed)));
                }
            });

            if let Some((ok, msg)) = &ui_state.import_status {
                ui.add_space(6.0);
                egui::Frame::NONE
                    .fill(if *ok {
                        theme::with_alpha(theme::ACCENT_GREEN, 40)
                    } else {
                        theme::BG_ERROR_BANNER
                    })
                    .corner_radius(CornerRadius::same(3))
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

fn icon_for_ext(ext: &str) -> EditorIcon {
    match ext {
        "glb" | "gltf" => EditorIcon::Cube3D,
        "png" | "jpg" | "jpeg" => EditorIcon::Texture,
        "ron" | "json" => EditorIcon::Scene,
        "wgsl" => EditorIcon::Shader,
        "wav" | "ogg" | "mp3" | "flac" => EditorIcon::Audio,
        "rf" => EditorIcon::Script,
        _ => EditorIcon::File,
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
