//! Entity Inspector Panel for live editing of Transform (Position, Rotation, Scale)
//! and attached 2D/3D components (`SpriteComponent2D`, `MeshComponent3D`, `LightComponent`,
//! `CameraComponent`).

use std::path::PathBuf;

use egui::{Color32, RichText};
use rustforge_animation::{PlaybackState, SkeletalAnimator, Skeleton, SpriteAnimator};
use rustforge_audio::AudioSourceComponent;
use rustforge_core::{Color, Transform, Vec3};
use rustforge_scene::{
    Active, CameraComponent, Entity, LightComponent, LightKind, MeshComponent3D, Name, Primitive3D,
    Scene, SpriteComponent2D, Tag,
};

use crate::ui::theme;
use crate::ui::{EditorAction, EditorUiState};

/// Draws the right Entity Inspector panel.
pub fn draw_inspector_panel(
    ctx: &egui::Context,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
) {
    egui::SidePanel::right("rustforge_inspector_panel")
        .resizable(true)
        .default_width(290.0)
        .width_range(230.0..=460.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("INSPECTOR").strong().color(theme::TEXT_MUTED));
            });
            ui.separator();

            let Some(entity) = ui_state.selected_entity else {
                ui.add_space(12.0);
                ui.label(
                    RichText::new("Select an entity in the Hierarchy panel to inspect and edit its Transform and Components.")
                        .color(theme::TEXT_MUTED),
                );
                return;
            };

            if !scene.world.is_alive(entity) {
                ui_state.selected_entity = None;
                return;
            }

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    draw_entity_header(ui, scene, entity);
                    ui.separator();
                    draw_transform_section(ui, ui_state, scene, entity);

                    if scene.world.get_component::<SpriteComponent2D>(entity).is_some() {
                        ui.separator();
                        draw_sprite_section(ui, ui_state, scene, entity);
                    }

                    if scene.world.get_component::<MeshComponent3D>(entity).is_some() {
                        ui.separator();
                        draw_mesh_section(ui, ui_state, scene, entity);
                    }

                    if scene.world.get_component::<LightComponent>(entity).is_some() {
                        ui.separator();
                        draw_light_section(ui, ui_state, scene, entity);
                    }

                    if scene.world.get_component::<CameraComponent>(entity).is_some() {
                        ui.separator();
                        draw_camera_section(ui, ui_state, scene, entity);
                    }

                    if scene.world.get_component::<SpriteAnimator>(entity).is_some() {
                        ui.separator();
                        draw_sprite_animator_section(ui, scene, entity);
                    }

                    if scene.world.get_component::<SkeletalAnimator>(entity).is_some() {
                        ui.separator();
                        draw_skeletal_animator_section(ui, scene, entity);
                    }

                    if scene
                        .world
                        .get_component::<AudioSourceComponent>(entity)
                        .is_some()
                    {
                        ui.separator();
                        draw_audio_source_section(ui, ui_state, scene, entity);
                    }

                    ui.separator();
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.menu_button("+ Add Component", |ui| {
                            if scene.world.get_component::<SpriteComponent2D>(entity).is_none()
                                && ui.button("Sprite 2D").clicked()
                            {
                                ui_state.push_action(EditorAction::AddComponent {
                                    entity,
                                    kind: "sprite2d",
                                });
                                ui.close_menu();
                            }
                            if scene.world.get_component::<MeshComponent3D>(entity).is_none()
                                && ui.button("Mesh 3D").clicked()
                            {
                                ui_state.push_action(EditorAction::AddComponent {
                                    entity,
                                    kind: "mesh3d",
                                });
                                ui.close_menu();
                            }
                            if scene.world.get_component::<LightComponent>(entity).is_none()
                                && ui.button("Light").clicked()
                            {
                                ui_state.push_action(EditorAction::AddComponent {
                                    entity,
                                    kind: "light",
                                });
                                ui.close_menu();
                            }
                            if scene.world.get_component::<CameraComponent>(entity).is_none()
                                && ui.button("Camera").clicked()
                            {
                                ui_state.push_action(EditorAction::AddComponent {
                                    entity,
                                    kind: "camera",
                                });
                                ui.close_menu();
                            }
                            if scene
                                .world
                                .get_component::<AudioSourceComponent>(entity)
                                .is_none()
                                && ui.button("Audio Source").clicked()
                            {
                                ui_state.push_action(EditorAction::AddComponent {
                                    entity,
                                    kind: "audio",
                                });
                                ui.close_menu();
                            }
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .button(RichText::new("Delete").color(theme::ACCENT_RED))
                                .clicked()
                            {
                                ui_state.push_action(EditorAction::DeleteEntity(entity));
                            }
                        });
                    });
                });
        });
}

fn draw_entity_header(ui: &mut egui::Ui, scene: &mut Scene, entity: Entity) {
    let mut active = scene
        .world
        .get_component::<Active>(entity)
        .is_none_or(|a| a.0);
    let mut name = scene
        .world
        .get_component::<Name>(entity)
        .map_or_else(|| format!("Entity #{}", entity.id()), |n| n.0.clone());

    ui.horizontal(|ui| {
        if ui.checkbox(&mut active, "").changed() {
            scene.world.insert_component(entity, Active(active));
        }
        if ui
            .add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY))
            .changed()
        {
            scene.world.insert_component(entity, Name::new(name));
        }
    });

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("ID: {} (gen {})", entity.id(), entity.generation()))
                .color(theme::TEXT_MUTED)
                .small(),
        );
        if let Some(tag) = scene.world.get_component::<Tag>(entity) {
            ui.separator();
            ui.label(
                RichText::new(format!("Tag: {}", tag.as_str()))
                    .color(theme::ACCENT_AMBER)
                    .small(),
            );
        }
    });
}

fn draw_transform_section(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    entity: Entity,
) {
    egui::CollapsingHeader::new(RichText::new("Transform").strong())
        .default_open(true)
        .show(ui, |ui| {
            let Some(mut transform) = scene.world.get_component::<Transform>(entity).copied() else {
                return;
            };
            let mut changed = false;
            let mut started_drag = false;

            let (c1, s1) = draw_vec3_row(ui, "Position", &mut transform.translation, 0.05);
            changed |= c1;
            started_drag |= s1;

            let mut euler = transform.euler_degrees();
            let (c2, s2) = draw_vec3_row(ui, "Rotation", &mut euler, 0.5);
            if c2 {
                transform.set_euler_degrees(euler);
                changed = true;
            }
            started_drag |= s2;

            let (c3, s3) = draw_vec3_row(ui, "Scale", &mut transform.scale, 0.02);
            changed |= c3;
            started_drag |= s3;

            ui.horizontal(|ui| {
                if ui.small_button("Reset Transform").clicked() {
                    ui_state.push_action(EditorAction::PushUndoSnapshot(
                        "Reset Transform".to_owned(),
                    ));
                    transform = Transform::IDENTITY;
                    changed = true;
                }
            });

            if started_drag {
                ui_state.push_action(EditorAction::PushUndoSnapshot(
                    "Edit Transform".to_owned(),
                ));
            }
            if changed {
                scene.world.insert_component(entity, transform);
                scene.update_global_transforms();
                ui_state.push_action(EditorAction::SyncPhysicsFromEntity(entity));
            }
        });
}

fn draw_vec3_row(ui: &mut egui::Ui, label: &str, v: &mut Vec3, speed: f32) -> (bool, bool) {
    let mut changed = false;
    let mut drag_started = false;
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(58.0, 18.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(label).color(theme::TEXT_MUTED));
            },
        );
        ui.colored_label(theme::ACCENT_RED, "X");
        let rx = ui.add(egui::DragValue::new(&mut v.x).speed(speed).fixed_decimals(2));
        changed |= rx.changed();
        drag_started |= rx.drag_started();

        ui.colored_label(theme::ACCENT_GREEN, "Y");
        let ry = ui.add(egui::DragValue::new(&mut v.y).speed(speed).fixed_decimals(2));
        changed |= ry.changed();
        drag_started |= ry.drag_started();

        ui.colored_label(theme::ACCENT_BLUE, "Z");
        let rz = ui.add(egui::DragValue::new(&mut v.z).speed(speed).fixed_decimals(2));
        changed |= rz.changed();
        drag_started |= rz.drag_started();
    });
    (changed, drag_started)
}

fn draw_sprite_section(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    entity: Entity,
) {
    let Some(mut sprite) = scene.world.get_component::<SpriteComponent2D>(entity).cloned() else {
        return;
    };
    let mut changed = false;

    egui::CollapsingHeader::new(RichText::new("Sprite 2D").strong())
        .default_open(true)
        .show(ui, |ui| {
            changed |= ui.checkbox(&mut sprite.visible, "Visible").changed();

            ui.horizontal(|ui| {
                ui.label("Tint");
                let mut rgba = [
                    sprite.color.r,
                    sprite.color.g,
                    sprite.color.b,
                    sprite.color.a,
                ];
                if ui.color_edit_button_rgba_unmultiplied(&mut rgba).changed() {
                    sprite.color = Color::rgba(rgba[0], rgba[1], rgba[2], rgba[3]);
                    changed = true;
                }
            });

            ui.horizontal(|ui| {
                ui.label("Size");
                changed |= ui
                    .add(egui::DragValue::new(&mut sprite.size.x).speed(1.0).prefix("W: "))
                    .changed();
                changed |= ui
                    .add(egui::DragValue::new(&mut sprite.size.y).speed(1.0).prefix("H: "))
                    .changed();
            });

            ui.horizontal(|ui| {
                ui.label("Layer");
                changed |= ui.add(egui::DragValue::new(&mut sprite.sorting_layer)).changed();
                ui.label("Z-Order");
                changed |= ui.add(egui::DragValue::new(&mut sprite.z_order)).changed();
            });

            ui.horizontal(|ui| {
                changed |= ui.checkbox(&mut sprite.flip_x, "Flip X").changed();
                changed |= ui.checkbox(&mut sprite.flip_y, "Flip Y").changed();
            });

            if let Some(tex) = &sprite.texture_asset {
                ui.label(RichText::new(format!("Texture: {tex}")).color(theme::TEXT_MUTED).small());
            }

            if ui
                .small_button(RichText::new("Remove Sprite 2D").color(theme::ACCENT_RED))
                .clicked()
            {
                ui_state.push_action(EditorAction::RemoveComponent {
                    entity,
                    kind: "sprite2d",
                });
            }
        });

    if changed {
        scene.world.insert_component(entity, sprite);
        ui_state.push_action(EditorAction::SyncEntityGpu(entity));
    }
}

fn draw_mesh_section(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    entity: Entity,
) {
    let Some(mut mesh) = scene.world.get_component::<MeshComponent3D>(entity).cloned() else {
        return;
    };
    let mut changed = false;

    egui::CollapsingHeader::new(RichText::new("Mesh 3D & PBR Material").strong())
        .default_open(true)
        .show(ui, |ui| {
            changed |= ui.checkbox(&mut mesh.visible, "Visible").changed();

            if let Some(asset) = &mesh.model_asset {
                ui.label(RichText::new(format!("Model Asset: {asset}")).color(theme::ACCENT_AMBER).small());
            } else {
                let current_prim = mesh.primitive.unwrap_or(Primitive3D::Cube);
                egui::ComboBox::from_label("Primitive")
                    .selected_text(format!("{current_prim:?}"))
                    .show_ui(ui, |ui| {
                        for prim in [
                            Primitive3D::Cube,
                            Primitive3D::Sphere,
                            Primitive3D::Plane,
                            Primitive3D::Cylinder,
                            Primitive3D::Capsule,
                        ] {
                            if ui
                                .selectable_label(mesh.primitive == Some(prim), format!("{prim:?}"))
                                .clicked()
                            {
                                mesh.primitive = Some(prim);
                                changed = true;
                            }
                        }
                    });
            }

            ui.horizontal(|ui| {
                ui.label("Base Color");
                let mut rgb = [mesh.base_color.r, mesh.base_color.g, mesh.base_color.b];
                if ui.color_edit_button_rgb(&mut rgb).changed() {
                    mesh.base_color = Color::rgb(rgb[0], rgb[1], rgb[2]);
                    changed = true;
                }
            });

            changed |= ui
                .add(egui::Slider::new(&mut mesh.roughness, 0.04..=1.0).text("Roughness"))
                .changed();
            changed |= ui
                .add(egui::Slider::new(&mut mesh.metallic, 0.0..=1.0).text("Metallic"))
                .changed();

            if ui
                .small_button(RichText::new("Remove Mesh 3D").color(theme::ACCENT_RED))
                .clicked()
            {
                ui_state.push_action(EditorAction::RemoveComponent {
                    entity,
                    kind: "mesh3d",
                });
            }
        });

    if changed {
        scene.world.insert_component(entity, mesh);
        ui_state.push_action(EditorAction::SyncEntityGpu(entity));
    }
}

fn draw_light_section(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    entity: Entity,
) {
    let Some(mut light) = scene.world.get_component::<LightComponent>(entity).copied() else {
        return;
    };
    let mut changed = false;

    egui::CollapsingHeader::new(RichText::new("Light").strong())
        .default_open(true)
        .show(ui, |ui| {
            egui::ComboBox::from_label("Kind")
                .selected_text(format!("{:?}", light.kind))
                .show_ui(ui, |ui| {
                    for kind in [
                        LightKind::Directional,
                        LightKind::Point,
                        LightKind::Spot,
                        LightKind::Light2D,
                    ] {
                        if ui
                            .selectable_label(light.kind == kind, format!("{kind:?}"))
                            .clicked()
                        {
                            light.kind = kind;
                            changed = true;
                        }
                    }
                });

            ui.horizontal(|ui| {
                ui.label("Color");
                let mut rgb = [light.color.r, light.color.g, light.color.b];
                if ui.color_edit_button_rgb(&mut rgb).changed() {
                    light.color = Color::rgb(rgb[0], rgb[1], rgb[2]);
                    changed = true;
                }
            });

            changed |= ui
                .add(egui::Slider::new(&mut light.intensity, 0.0..=10.0).text("Intensity"))
                .changed();
            if light.kind != LightKind::Directional {
                changed |= ui
                    .add(egui::Slider::new(&mut light.range, 0.5..=400.0).text("Range"))
                    .changed();
            }

            if ui
                .small_button(RichText::new("Remove Light").color(theme::ACCENT_RED))
                .clicked()
            {
                ui_state.push_action(EditorAction::RemoveComponent {
                    entity,
                    kind: "light",
                });
            }
        });

    if changed {
        scene.world.insert_component(entity, light);
    }
}

fn draw_camera_section(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    entity: Entity,
) {
    let Some(mut cam) = scene.world.get_component::<CameraComponent>(entity).copied() else {
        return;
    };
    let mut changed = false;

    egui::CollapsingHeader::new(RichText::new("Camera").strong())
        .default_open(true)
        .show(ui, |ui| {
            changed |= ui.checkbox(&mut cam.primary, "Primary Camera").changed();
            changed |= ui.checkbox(&mut cam.is_2d, "2D Orthographic").changed();
            if cam.is_2d {
                changed |= ui
                    .add(egui::Slider::new(&mut cam.orthographic_size, 0.1..=10.0).text("Ortho Zoom"))
                    .changed();
            } else {
                changed |= ui
                    .add(egui::Slider::new(&mut cam.fov_y_degrees, 20.0..=110.0).text("FOV (deg)"))
                    .changed();
            }
            ui.label(
                RichText::new(format!("Clip: {:.2} .. {:.1}", cam.near, cam.far))
                    .color(Color32::from_rgb(138, 146, 165))
                    .small(),
            );

            if ui
                .small_button(RichText::new("Remove Camera").color(theme::ACCENT_RED))
                .clicked()
            {
                ui_state.push_action(EditorAction::RemoveComponent {
                    entity,
                    kind: "camera",
                });
            }
        });

    if changed {
        scene.world.insert_component(entity, cam);
    }
}

fn draw_sprite_animator_section(ui: &mut egui::Ui, scene: &mut Scene, entity: Entity) {
    let Some(mut animator) = scene.world.get_component::<SpriteAnimator>(entity).cloned() else {
        return;
    };
    let mut changed = false;

    egui::CollapsingHeader::new(RichText::new("2D Sprite Animation").strong())
        .default_open(true)
        .show(ui, |ui| {
            let clip_names = animator.clip_names();
            let current_state = animator.active_state().unwrap_or("None").to_owned();
            egui::ComboBox::from_label("State")
                .selected_text(&current_state)
                .show_ui(ui, |ui| {
                    for name in &clip_names {
                        if ui
                            .selectable_label(current_state == *name, name)
                            .clicked()
                        {
                            animator.play(name);
                            changed = true;
                        }
                    }
                });

            ui.horizontal(|ui| {
                let state = animator.playback_state();
                if ui
                    .selectable_label(state == PlaybackState::Playing, "Play")
                    .clicked()
                {
                    animator.resume();
                    changed = true;
                }
                if ui
                    .selectable_label(state == PlaybackState::Paused, "Pause")
                    .clicked()
                {
                    animator.pause();
                    changed = true;
                }
                if ui
                    .selectable_label(state == PlaybackState::Stopped, "Stop")
                    .clicked()
                {
                    animator.stop();
                    changed = true;
                }
            });

            let mut speed = animator.speed();
            if ui
                .add(egui::Slider::new(&mut speed, 0.0..=4.0).text("Speed"))
                .changed()
            {
                animator.set_speed(speed);
                changed = true;
            }

            if let Some(clip) = animator.active_clip_mut() {
                changed |= ui
                    .add(egui::Slider::new(&mut clip.fps, 0.5..=24.0).text("FPS"))
                    .changed();
                changed |= ui.checkbox(&mut clip.looping, "Loop").changed();
            }

            if let Some(frame_count) = animator.active_clip().map(|c| c.frames.len()) {
                if frame_count > 1 {
                    let mut cursor = animator.frame_cursor();
                    if ui
                        .add(egui::Slider::new(&mut cursor, 0..=(frame_count - 1)).text("Frame"))
                        .changed()
                    {
                        animator.set_frame_cursor(cursor);
                        changed = true;
                    }
                }
            }
        });

    if changed {
        scene.world.insert_component(entity, animator);
    }
}

fn draw_skeletal_animator_section(ui: &mut egui::Ui, scene: &mut Scene, entity: Entity) {
    let Some(mut animator) = scene
        .world
        .get_component::<SkeletalAnimator>(entity)
        .cloned()
    else {
        return;
    };
    let joint_count = scene
        .world
        .get_component::<Skeleton>(entity)
        .map_or(0, Skeleton::joint_count);
    let mut changed = false;

    egui::CollapsingHeader::new(RichText::new("3D Skeletal Animation").strong())
        .default_open(true)
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("Skeleton Joints: {joint_count}"))
                    .small()
                    .color(theme::TEXT_MUTED),
            );

            let clip_names = animator.clip_names();
            let current_clip = animator.active_clip_name().unwrap_or("None").to_owned();
            egui::ComboBox::from_label("Clip")
                .selected_text(&current_clip)
                .show_ui(ui, |ui| {
                    for name in &clip_names {
                        if ui.selectable_label(current_clip == *name, name).clicked() {
                            animator.play(name);
                            changed = true;
                        }
                    }
                });

            ui.horizontal(|ui| {
                let state = animator.playback_state();
                if ui
                    .selectable_label(state == PlaybackState::Playing, "Play")
                    .clicked()
                {
                    animator.resume();
                    changed = true;
                }
                if ui
                    .selectable_label(state == PlaybackState::Paused, "Pause")
                    .clicked()
                {
                    animator.pause();
                    changed = true;
                }
                if ui
                    .selectable_label(state == PlaybackState::Stopped, "Stop")
                    .clicked()
                {
                    animator.stop();
                    changed = true;
                }
            });

            let mut speed = animator.speed();
            if ui
                .add(egui::Slider::new(&mut speed, 0.0..=4.0).text("Speed"))
                .changed()
            {
                animator.set_speed(speed);
                changed = true;
            }

            if let Some(clip) = animator.active_clip_mut() {
                changed |= ui.checkbox(&mut clip.looping, "Loop").changed();
            }

            if let Some(duration) = animator.active_clip().map(|c| c.duration) {
                let mut t = animator.current_time();
                if ui
                    .add(egui::Slider::new(&mut t, 0.0..=duration).text("Time (s)"))
                    .changed()
                {
                    animator.set_current_time(t);
                    changed = true;
                }
            }
        });

    if changed {
        scene.world.insert_component(entity, animator);
    }
}

fn draw_audio_source_section(
    ui: &mut egui::Ui,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    entity: Entity,
) {
    let Some(mut audio) = scene
        .world
        .get_component::<AudioSourceComponent>(entity)
        .cloned()
    else {
        return;
    };
    let mut changed = false;

    egui::CollapsingHeader::new(RichText::new("Audio Source (Kira)").strong())
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Clip");
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut audio.clip_path).desired_width(f32::INFINITY))
                    .changed();
            });
            ui.horizontal(|ui| {
                for (label, path) in [
                    ("jump", "assets/audio/jump.wav"),
                    ("bounce", "assets/audio/bounce.wav"),
                    ("chime", "assets/audio/chime.wav"),
                ] {
                    if ui.small_button(label).clicked() {
                        audio.clip_path = path.to_owned();
                        changed = true;
                    }
                }
            });

            changed |= ui
                .add(egui::Slider::new(&mut audio.volume, 0.0..=1.0).text("Volume"))
                .changed();
            ui.horizontal(|ui| {
                changed |= ui.checkbox(&mut audio.looping, "Looping").changed();
                changed |= ui.checkbox(&mut audio.play_on_start, "Play on Start").changed();
            });

            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new("Play Clip").fill(Color32::from_rgb(24, 130, 68)))
                    .clicked()
                {
                    ui_state.push_action(EditorAction::PlayAudioFile {
                        path: PathBuf::from(&audio.clip_path),
                        volume: audio.volume,
                        looping: audio.looping,
                    });
                }
                if ui.button("Stop All").clicked() {
                    ui_state.push_action(EditorAction::StopAllAudio);
                }
                if ui
                    .small_button(RichText::new("Remove").color(theme::ACCENT_RED))
                    .clicked()
                {
                    ui_state.push_action(EditorAction::RemoveComponent {
                        entity,
                        kind: "audio",
                    });
                }
            });
        });

    if changed {
        scene.world.insert_component(entity, audio);
    }
}
