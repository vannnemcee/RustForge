//! Unity-style **Hierarchy** panel rendered inside a dockable tab:
//! parent-child tree with crisp indentation, monochrome vector type icons,
//! drag-and-drop reparenting, `F2` inline rename, and full right-click context menu.

use egui::{Color32, RichText};
use rustforge_scene::{
    Active, CameraComponent, Children, Entity, GameObjectKind, LightComponent, MeshComponent3D,
    Name, Parent, Scene, ScriptComponent, SpriteComponent2D,
};

use crate::ui::icons::{EditorIcon, draw_icon};
use crate::ui::theme;
use crate::ui::{EditorAction, EditorUiState};

/// Draws the Hierarchy panel contents inside a dockable `egui_dock` tab.
pub fn draw_hierarchy_contents(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
) {
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut ui_state.hierarchy_search)
                .hint_text("Search hierarchy...")
                .desired_width((ui.available_width() - 62.0).max(80.0)),
        );
        ui.menu_button("+ Add", |ui| {
            draw_create_menu_items(ui, ui_state, None);
        });
    });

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

    let scroll_resp = egui::ScrollArea::vertical()
        .id_salt("hierarchy_tree_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for root in roots {
                draw_entity_node(ui, ui_state, scene, root, &search_lower);
            }
            // Empty space at bottom allows right-clicking to create root GameObjects
            let leftover = (ui.available_height()).max(32.0);
            let (_, empty_resp) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(60.0), leftover),
                egui::Sense::click(),
            );
            empty_resp.context_menu(|ui| {
                ui.menu_button("Create", |ui| {
                    draw_create_menu_items(ui, ui_state, None);
                });
            });
        });
    let _ = scroll_resp;
}

fn draw_create_menu_items(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    parent: Option<Entity>,
) {
    if ui.button("Create Empty").clicked() {
        ui_state.push_action(EditorAction::CreateGameObject {
            kind: GameObjectKind::Empty,
            parent,
        });
        ui.close_menu();
    }
    ui.separator();
    ui.menu_button("3D Object", |ui| {
        for (label, kind) in [
            ("Cube", GameObjectKind::Cube3D),
            ("Sphere", GameObjectKind::Sphere3D),
            ("Plane", GameObjectKind::Plane3D),
            ("Cylinder", GameObjectKind::Cylinder3D),
            ("Capsule", GameObjectKind::Capsule3D),
        ] {
            if ui.button(label).clicked() {
                ui_state.push_action(EditorAction::CreateGameObject { kind, parent });
                ui.close_menu();
            }
        }
    });
    ui.menu_button("2D Object", |ui| {
        for (label, kind) in [
            ("Sprite", GameObjectKind::Sprite2D),
            ("2D Camera", GameObjectKind::Camera2D),
            ("2D Light", GameObjectKind::Light2D),
        ] {
            if ui.button(label).clicked() {
                ui_state.push_action(EditorAction::CreateGameObject { kind, parent });
                ui.close_menu();
            }
        }
    });
    ui.menu_button("Light", |ui| {
        for (label, kind) in [
            ("Directional Light", GameObjectKind::DirectionalLight3D),
            ("Point Light", GameObjectKind::PointLight3D),
            ("Spot Light", GameObjectKind::SpotLight3D),
        ] {
            if ui.button(label).clicked() {
                ui_state.push_action(EditorAction::CreateGameObject { kind, parent });
                ui.close_menu();
            }
        }
    });
    if ui.button("Camera (3D)").clicked() {
        ui_state.push_action(EditorAction::CreateGameObject {
            kind: GameObjectKind::Camera3D,
            parent,
        });
        ui.close_menu();
    }
}

fn entity_icon(scene: &Scene, entity: Entity) -> EditorIcon {
    if scene.world.get_component::<CameraComponent>(entity).is_some() {
        EditorIcon::Camera
    } else if scene.world.get_component::<LightComponent>(entity).is_some() {
        EditorIcon::Light
    } else if scene.world.get_component::<MeshComponent3D>(entity).is_some() {
        EditorIcon::Cube3D
    } else if scene.world.get_component::<SpriteComponent2D>(entity).is_some() {
        EditorIcon::Sprite2D
    } else if scene.world.get_component::<ScriptComponent>(entity).is_some() {
        EditorIcon::Script
    } else {
        EditorIcon::Empty
    }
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
    let icon = entity_icon(scene, entity);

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
            let mut active = is_active;
            if ui
                .checkbox(&mut active, "")
                .on_hover_text("Toggle entity active")
                .changed()
            {
                scene.world.insert_component(entity, Active(active));
            }

            let icon_col = if is_selected {
                Color32::WHITE
            } else if is_active {
                theme::TEXT_MUTED
            } else {
                theme::TEXT_DIM
            };
            draw_icon(ui, icon, 13.0, icon_col);

            if is_renaming {
                let mut draft = name_str.clone();
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut draft)
                        .desired_width(140.0)
                        .id_salt(("rename_entity", entity.id())),
                );
                if ui_state.rename_just_started {
                    resp.request_focus();
                    ui_state.rename_just_started = false;
                }
                if resp.changed() {
                    scene.world.insert_component(entity, Name::new(draft));
                }
                if resp.lost_focus()
                    || ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape))
                {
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
                    ui_state.rename_just_started = true;
                }
                if resp.drag_started() {
                    ui_state.dragging_hierarchy_entity = Some(entity);
                }
                if let Some(dragged) = ui_state.dragging_hierarchy_entity {
                    if dragged != entity && resp.hovered() {
                        ui.painter().rect_stroke(
                            resp.rect.expand(1.0),
                            2.0,
                            egui::Stroke::new(1.5_f32, theme::ACCENT_BLUE),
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
                    ui.menu_button("Create Child", |ui| {
                        draw_create_menu_items(ui, ui_state, Some(entity));
                    });
                    ui.separator();
                    if ui.button("Duplicate  (Ctrl+D)").clicked() {
                        ui_state.push_action(EditorAction::DuplicateEntity(entity));
                        ui.close_menu();
                    }
                    if ui.button("Rename  (F2)").clicked() {
                        ui_state.selected_entity = Some(entity);
                        ui_state.renaming_entity = Some(entity);
                        ui_state.rename_just_started = true;
                        ui.close_menu();
                    }
                    if has_parent && ui.button("Unparent").clicked() {
                        ui_state.push_action(EditorAction::UnparentEntity(entity));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .button(RichText::new("Delete  (Del)").color(theme::ACCENT_RED))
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
