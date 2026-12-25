//! Scene Hierarchy Panel displaying all entities in a parent-child tree with
//! search, creation, selection, inline renaming, visibility toggles, and deletion.

use egui::RichText;
use rustforge_scene::{Active, Children, Entity, GameObjectKind, Name, Parent, Scene};

use crate::ui::theme;
use crate::ui::{EditorAction, EditorUiState};

/// Draws the left Scene Hierarchy panel.
pub fn draw_hierarchy_panel(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
) {
    egui::SidePanel::left("rustforge_hierarchy_panel")
        .resizable(true)
        .default_width(240.0)
        .width_range(180.0..=420.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("HIERARCHY").strong().color(theme::TEXT_MUTED));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button("+ Add", |ui| {
                        for (label, kind) in [
                            ("Empty Object", GameObjectKind::Empty),
                            ("2D Sprite", GameObjectKind::Sprite2D),
                            ("3D Cube", GameObjectKind::Cube3D),
                            ("3D Sphere", GameObjectKind::Sphere3D),
                            ("3D Plane", GameObjectKind::Plane3D),
                            ("3D Cylinder", GameObjectKind::Cylinder3D),
                            ("3D Capsule", GameObjectKind::Capsule3D),
                            ("Point Light", GameObjectKind::PointLight3D),
                            ("Spot Light", GameObjectKind::SpotLight3D),
                        ] {
                            if ui.button(label).clicked() {
                                ui_state.push_action(EditorAction::CreateGameObject {
                                    kind,
                                    parent: None,
                                });
                                ui.close_menu();
                            }
                        }
                    });
                });
            });

            ui.add(
                egui::TextEdit::singleline(&mut ui_state.hierarchy_search)
                    .hint_text("Filter entities...")
                    .desired_width(f32::INFINITY),
            );

            // Drop zone at top to unparent a dragged child entity back to scene root
            if let Some(dragged) = ui_state.dragging_hierarchy_entity {
                let drop_zone = ui.add(
                    egui::Button::new(
                        RichText::new("Drop here to move to Scene Root")
                            .color(theme::ACCENT_AMBER)
                            .small(),
                    )
                    .min_size(egui::vec2(ui.available_width(), 22.0)),
                );
                if drop_zone.hovered() && ui.input(|i| i.pointer.primary_released()) {
                    ui_state.push_action(EditorAction::UnparentEntity(dragged));
                    ui_state.dragging_hierarchy_entity = None;
                }
            }

            ui.separator();

            let search_lower = ui_state.hierarchy_search.trim().to_ascii_lowercase();
            let roots = scene.world.root_entities();

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for root in roots {
                        draw_entity_node(ui, ui_state, scene, root, &search_lower);
                    }
                });
        });
}

fn entity_matches_filter(scene: &Scene, entity: Entity, filter: &str) -> bool {
    if filter.is_empty() {
        return true;
    }
    let name_matches = scene
        .world
        .get_component::<Name>(entity)
        .is_some_and(|n| n.as_str().to_ascii_lowercase().contains(filter));
    if name_matches {
        return true;
    }
    if let Some(children) = scene.world.get_component::<Children>(entity) {
        return children
            .as_slice()
            .iter()
            .any(|&child| entity_matches_filter(scene, child, filter));
    }
    false
}

fn draw_entity_node(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    entity: Entity,
    filter: &str,
) {
    if !entity_matches_filter(scene, entity, filter) {
        return;
    }

    let children: Vec<Entity> = scene
        .world
        .get_component::<Children>(entity)
        .map(|c| c.as_slice().to_vec())
        .unwrap_or_default();

    let is_selected = ui_state.selected_entity == Some(entity);
    let is_renaming = ui_state.renaming_entity == Some(entity);
    let has_parent = scene.world.get_component::<Parent>(entity).is_some();

    let name_str = scene
        .world
        .get_component::<Name>(entity)
        .map_or_else(|| format!("Entity #{}", entity.id()), |n| n.0.clone());
    let is_active = scene
        .world
        .get_component::<Active>(entity)
        .is_none_or(|a| a.0);

    let draw_row = |ui: &mut egui::Ui, ui_state: &mut EditorUiState, scene: &mut Scene| {
        ui.horizontal(|ui| {
            // Active toggle checkbox
            let mut active = is_active;
            if ui
                .checkbox(&mut active, "")
                .on_hover_text("Toggle entity active")
                .changed()
            {
                scene.world.insert_component(entity, Active(active));
            }

            if is_renaming {
                let mut draft = name_str.clone();
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut draft)
                        .desired_width(140.0)
                        .id_salt(("rename_entity", entity.id())),
                );
                if resp.changed() {
                    scene.world.insert_component(entity, Name::new(draft));
                }
                if resp.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    ui_state.renaming_entity = None;
                }
            } else {
                let text = if is_active {
                    RichText::new(&name_str)
                } else {
                    RichText::new(&name_str).color(theme::TEXT_MUTED).strikethrough()
                };
                let resp = ui
                    .add(egui::SelectableLabel::new(is_selected, text))
                    .interact(egui::Sense::drag());
                if resp.clicked() {
                    ui_state.selected_entity = Some(entity);
                }
                if resp.double_clicked() {
                    ui_state.selected_entity = Some(entity);
                    ui_state.renaming_entity = Some(entity);
                }
                if resp.drag_started() {
                    ui_state.dragging_hierarchy_entity = Some(entity);
                }
                if let Some(dragged) = ui_state.dragging_hierarchy_entity {
                    if dragged != entity && resp.hovered() {
                        ui.painter().rect_stroke(
                            resp.rect.expand(1.0),
                            2.0,
                            egui::Stroke::new(1.5_f32, theme::ACCENT_AMBER),
                            egui::StrokeKind::Outside,
                        );
                        if ui.input(|i| i.pointer.primary_released()) {
                            ui_state.push_action(EditorAction::ReparentEntity {
                                child: dragged,
                                new_parent: entity,
                            });
                            ui_state.dragging_hierarchy_entity = None;
                        }
                    }
                }
                resp.context_menu(|ui| {
                    if ui.button("Rename").clicked() {
                        ui_state.selected_entity = Some(entity);
                        ui_state.renaming_entity = Some(entity);
                        ui.close_menu();
                    }
                    if ui.button("Create Empty Child").clicked() {
                        ui_state.push_action(EditorAction::CreateGameObject {
                            kind: GameObjectKind::Empty,
                            parent: Some(entity),
                        });
                        ui.close_menu();
                    }
                    if ui.button("Create Child Sphere").clicked() {
                        ui_state.push_action(EditorAction::CreateGameObject {
                            kind: GameObjectKind::Sphere3D,
                            parent: Some(entity),
                        });
                        ui.close_menu();
                    }
                    if ui.button("Duplicate").clicked() {
                        ui_state.push_action(EditorAction::DuplicateEntity(entity));
                        ui.close_menu();
                    }
                    if has_parent && ui.button("Unparent").clicked() {
                        ui_state.push_action(EditorAction::UnparentEntity(entity));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .button(RichText::new("Delete").color(theme::ACCENT_RED))
                        .clicked()
                    {
                        ui_state.push_action(EditorAction::DeleteEntity(entity));
                        ui.close_menu();
                    }
                });
            }
        });
    };

    if children.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            draw_row(ui, ui_state, scene);
        });
    } else {
        egui::collapsing_header::CollapsingState::load_with_default_open(
            ui.ctx(),
            ui.make_persistent_id(("hierarchy_node", entity.id())),
            true,
        )
        .show_header(ui, |ui| {
            draw_row(ui, ui_state, scene);
        })
        .body(|ui| {
            for child in children {
                draw_entity_node(ui, ui_state, scene, child, filter);
            }
        });
    }
}
