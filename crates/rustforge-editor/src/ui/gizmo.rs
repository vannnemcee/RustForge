//! Interactive 2D & 3D Scene Viewport overlays:
//! - 3D ground grid & XYZ orientation triad indicator
//! - 2D world grid & sprite selection outline
//! - Direct mouse raycast / world-space object picking
//! - Interactive Move, Rotate, and Scale transform gizmos with optional grid snapping

use egui::{Color32, Pos2, Rect, Stroke, Vec2 as EguiVec2};
use rustforge_core::{Mat4, Quat, Transform, Vec2, Vec3, Vec4, WorkspaceMode};
use rustforge_renderer_2d::Camera2D;
use rustforge_renderer_3d::Camera3D;
use rustforge_scene::{
    Active, Entity, GlobalTransform, MeshComponent3D, Name, Parent, Primitive3D, Scene,
    SpriteComponent2D,
};

use crate::ui::theme;
use crate::ui::{EditorAction, EditorTool, EditorUiState};

/// Axis or plane handle being manipulated by a transform gizmo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GizmoAxis {
    /// Local/World X axis (Red).
    X,
    /// Local/World Y axis (Green).
    Y,
    /// Local/World Z axis (Blue).
    Z,
    /// Free 2D XY translation handle.
    FreeXY,
    /// Uniform scale handle.
    Uniform,
}

/// Active gizmo drag transaction tracked across frames while the mouse button is held.
#[derive(Debug, Clone)]
pub struct ActiveGizmoDrag {
    /// Entity being transformed.
    pub entity: Entity,
    /// Active tool (`Move`, `Rotate`, or `Scale`).
    pub tool: EditorTool,
    /// Grabbed handle axis.
    pub axis: GizmoAxis,
    /// Cursor position in logical egui points when the drag began.
    pub start_mouse: Pos2,
    /// Entity local [`Transform`] captured when the drag began.
    pub start_local: Transform,
    /// Entity world position when the drag began.
    pub start_world_pos: Vec3,
    /// Projected screen-space direction of the grabbed axis (normalized, length > 0).
    pub screen_axis: EguiVec2,
    /// World units per logical pixel along the grabbed axis.
    pub world_per_pixel: f32,
}

/// Snaps a scalar value to the nearest multiple of `step` when `step > 0`.
#[must_use]
pub fn snap_value(value: f32, step: f32) -> f32 {
    if step > f32::EPSILON {
        (value / step).round() * step
    } else {
        value
    }
}

/// Projects a 3D world-space point into logical `egui` viewport coordinates.
///
/// Returns `Some((screen_pos, ndc_z))` when the point lies in front of the camera.
#[must_use]
pub fn project_world_to_viewport_3d(
    view_proj: Mat4,
    world_pos: Vec3,
    rect: Rect,
) -> Option<(Pos2, f32)> {
    let clip = view_proj * Vec4::new(world_pos.x, world_pos.y, world_pos.z, 1.0);
    if clip.w <= 0.001 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    let sx = rect.min.x + (ndc.x * 0.5 + 0.5) * rect.width();
    let sy = rect.min.y + (0.5 - ndc.y * 0.5) * rect.height();
    Some((Pos2::new(sx, sy), ndc.z))
}

/// Unprojects a logical `egui` viewport cursor coordinate into a 3D world ray `(origin, dir)`.
///
/// Works accurately for both Perspective and Orthographic [`Camera3D`] projections.
#[must_use]
pub fn screen_ray_3d(cam: &Camera3D, rect: Rect, screen_pos: Pos2) -> (Vec3, Vec3) {
    let width = rect.width().max(1.0);
    let height = rect.height().max(1.0);
    let ndc_x = ((screen_pos.x - rect.min.x) / width) * 2.0 - 1.0;
    let ndc_y = 1.0 - ((screen_pos.y - rect.min.y) / height) * 2.0;

    let inv_vp = cam.view_projection_matrix().inverse();
    let near_clip = inv_vp * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
    let far_clip = inv_vp * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);

    let near_world = near_clip.truncate() / near_clip.w.max(1e-6);
    let far_world = far_clip.truncate() / far_clip.w.max(1e-6);
    let dir = (far_world - near_world).normalize_or_zero();
    (near_world, dir)
}

/// Computes the closest positive ray-sphere intersection distance `t`, if any.
#[must_use]
pub fn intersect_ray_sphere(
    ray_origin: Vec3,
    ray_dir: Vec3,
    center: Vec3,
    radius: f32,
) -> Option<f32> {
    let oc = ray_origin - center;
    let b = oc.dot(ray_dir);
    let c = oc.length_squared() - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let sqrt_d = disc.sqrt();
    let t0 = -b - sqrt_d;
    if t0 >= 0.0 {
        Some(t0)
    } else {
        let t1 = -b + sqrt_d;
        (t1 >= 0.0).then_some(t1)
    }
}

/// Intersects a 3D ray with a horizontal plane `y = plane_y`.
#[must_use]
pub fn intersect_ray_plane_y(ray_origin: Vec3, ray_dir: Vec3, plane_y: f32) -> Option<Vec3> {
    if ray_dir.y.abs() < 1e-5 {
        return None;
    }
    let t = (plane_y - ray_origin.y) / ray_dir.y;
    if (0.0..500.0).contains(&t) {
        Some(ray_origin + ray_dir * t)
    } else {
        None
    }
}

/// Converts a 2D world coordinate into logical `egui` viewport coordinates.
#[must_use]
pub fn project_world_to_viewport_2d(cam: &Camera2D, world_pos: Vec2, rect: Rect) -> Pos2 {
    let clip = cam.view_projection_matrix() * Vec4::new(world_pos.x, world_pos.y, 0.0, 1.0);
    let sx = rect.min.x + (clip.x * 0.5 + 0.5) * rect.width();
    let sy = rect.min.y + (0.5 - clip.y * 0.5) * rect.height();
    Pos2::new(sx, sy)
}

/// Converts a logical `egui` viewport position into 2D world coordinates.
#[must_use]
pub fn viewport_to_world_2d(cam: &Camera2D, rect: Rect, screen_pos: Pos2) -> Vec2 {
    let norm_x = (screen_pos.x - rect.min.x) / rect.width().max(1.0);
    let norm_y = (screen_pos.y - rect.min.y) / rect.height().max(1.0);
    let cam_pixel = Vec2::new(norm_x * cam.viewport_size.x, norm_y * cam.viewport_size.y);
    cam.screen_to_world(cam_pixel)
}

/// Computes the minimum Euclidean distance from point `p` to line segment `a..b`.
#[must_use]
pub fn point_to_segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq < 1e-4 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    let proj = a + ab * t;
    p.distance(proj)
}

/// Raycasts active visible 3D scene entities under `screen_pos`, prioritizing foreground
/// meshes over the horizontal `Ground Plane`.
#[must_use]
pub fn pick_entity_3d(
    scene: &Scene,
    cam: &Camera3D,
    rect: Rect,
    screen_pos: Pos2,
) -> Option<Entity> {
    let (ray_origin, ray_dir) = screen_ray_3d(cam, rect, screen_pos);
    let mut best_foreground: Option<(Entity, f32)> = None;
    let mut best_plane: Option<(Entity, f32)> = None;

    for (entity, global, mesh_desc) in scene.world.query_two::<GlobalTransform, MeshComponent3D>() {
        let is_active = scene
            .world
            .get_component::<Active>(entity)
            .is_none_or(|a| a.0);
        if !is_active || !mesh_desc.visible {
            continue;
        }

        let tr = global.transform();
        let max_scale = tr.scale.x.abs().max(tr.scale.y.abs()).max(tr.scale.z.abs()).max(0.1);

        if mesh_desc.primitive == Some(Primitive3D::Plane) {
            if let Some(hit) = intersect_ray_plane_y(ray_origin, ray_dir, tr.translation.y) {
                let dx = (hit.x - tr.translation.x).abs();
                let dz = (hit.z - tr.translation.z).abs();
                if dx <= 6.0 * max_scale && dz <= 6.0 * max_scale {
                    let dist = (hit - ray_origin).length();
                    if best_plane.is_none_or(|(_, d)| dist < d) {
                        best_plane = Some((entity, dist));
                    }
                }
            }
            continue;
        }

        let base_radius = match mesh_desc.primitive {
            Some(Primitive3D::Cube) => 0.92,
            Some(Primitive3D::Sphere) => 0.68,
            Some(Primitive3D::Cylinder) => 0.82,
            Some(Primitive3D::Capsule) => 0.88,
            Some(Primitive3D::Plane) => 6.0,
            None => 0.95, // Imported GLB model
        };
        let center = if mesh_desc.primitive.is_none() {
            tr.translation + Vec3::new(0.0, 0.55 * max_scale, 0.0)
        } else {
            tr.translation
        };

        if let Some(t) = intersect_ray_sphere(ray_origin, ray_dir, center, base_radius * max_scale) {
            if best_foreground.is_none_or(|(_, best_t)| t < best_t) {
                best_foreground = Some((entity, t));
            }
        }
    }

    best_foreground.or(best_plane).map(|(e, _)| e)
}

/// Hit-tests active visible 2D sprite entities under `screen_pos`, ordered front-to-back.
#[must_use]
pub fn pick_entity_2d(
    scene: &Scene,
    cam: &Camera2D,
    rect: Rect,
    screen_pos: Pos2,
) -> Option<Entity> {
    let world_pt = viewport_to_world_2d(cam, rect, screen_pos);
    let mut candidates: Vec<(i32, i32, bool, Entity)> = Vec::new();

    for (entity, global, sprite) in scene.world.query_two::<GlobalTransform, SpriteComponent2D>() {
        let is_active = scene
            .world
            .get_component::<Active>(entity)
            .is_none_or(|a| a.0);
        if !is_active || !sprite.visible {
            continue;
        }

        let tr = global.transform();
        let half_w = (sprite.size.x * tr.scale.x.abs() * 0.5).max(8.0);
        let half_h = (sprite.size.y * tr.scale.y.abs() * 0.5).max(8.0);
        let center = Vec2::new(tr.translation.x, tr.translation.y);

        if (world_pt.x - center.x).abs() <= half_w && (world_pt.y - center.y).abs() <= half_h {
            let is_backdrop = scene
                .world
                .get_component::<Name>(entity)
                .is_some_and(|n| n.as_str() == "2D Backdrop Grid");
            candidates.push((sprite.sorting_layer, sprite.z_order, is_backdrop, entity));
        }
    }

    // Prefer foreground sprites over backdrop, then highest sorting_layer and z_order
    candidates.sort_by(|a, b| {
        a.2.cmp(&b.2)
            .then_with(|| b.0.cmp(&a.0))
            .then_with(|| b.1.cmp(&a.1))
    });
    candidates.first().map(|c| c.3)
}

/// Renders viewport grids, axis indicator, selection outlines, and handles interactive
/// picking + Move/Rotate/Scale gizmos inside the Scene Viewport rect.
#[allow(clippy::too_many_arguments)]
pub fn draw_and_interact_viewport_overlays(
    ui: &egui::Ui,
    rect: Rect,
    response: &egui::Response,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    camera_2d: &Camera2D,
    camera_3d: &Camera3D,
    workspace: WorkspaceMode,
) {
    let painter = ui.painter_at(rect);

    match workspace {
        WorkspaceMode::Mode3D => {
            if ui_state.show_grid {
                draw_grid_3d(&painter, rect, camera_3d);
            }
            draw_axis_indicator_3d(&painter, rect, camera_3d);
            interact_3d_gizmo_and_picking(ui, &painter, rect, response, ui_state, scene, camera_3d);
        }
        WorkspaceMode::Mode2D => {
            if ui_state.show_grid {
                draw_grid_2d(&painter, rect, camera_2d, ui_state.grid_snap_2d);
            }
            interact_2d_gizmo_and_picking(ui, &painter, rect, response, ui_state, scene, camera_2d);
        }
    }
}

fn draw_grid_3d(painter: &egui::Painter, rect: Rect, cam: &Camera3D) {
    let vp = cam.view_projection_matrix();
    let half_extent = 10i32;

    for i in -half_extent..=half_extent {
        let f = i as f32;
        let (x_col, z_col, width) = if i == 0 {
            (
                theme::GIZMO_GRID_X,
                theme::GIZMO_GRID_Z,
                1.6_f32,
            )
        } else if i % 5 == 0 {
            (
                theme::GIZMO_GRID_MAJOR,
                theme::GIZMO_GRID_MAJOR,
                1.1_f32,
            )
        } else {
            (
                theme::GIZMO_GRID_MINOR,
                theme::GIZMO_GRID_MINOR,
                1.0_f32,
            )
        };

        // Line parallel to X at z = f
        draw_clipped_line_3d(
            painter,
            vp,
            rect,
            Vec3::new(-half_extent as f32, 0.01, f),
            Vec3::new(half_extent as f32, 0.01, f),
            Stroke::new(width, x_col),
        );
        // Line parallel to Z at x = f
        draw_clipped_line_3d(
            painter,
            vp,
            rect,
            Vec3::new(f, 0.01, -half_extent as f32),
            Vec3::new(f, 0.01, half_extent as f32),
            Stroke::new(width, z_col),
        );
    }
}

fn draw_clipped_line_3d(
    painter: &egui::Painter,
    vp: Mat4,
    rect: Rect,
    a: Vec3,
    b: Vec3,
    stroke: Stroke,
) {
    let ca = vp * Vec4::new(a.x, a.y, a.z, 1.0);
    let cb = vp * Vec4::new(b.x, b.y, b.z, 1.0);
    let near_w = 0.05_f32;
    if ca.w <= near_w && cb.w <= near_w {
        return;
    }
    let (pa, pb) = if ca.w <= near_w {
        let t = (near_w - ca.w) / (cb.w - ca.w);
        (ca.lerp(cb, t), cb)
    } else if cb.w <= near_w {
        let t = (near_w - cb.w) / (ca.w - cb.w);
        (ca, cb.lerp(ca, t))
    } else {
        (ca, cb)
    };

    let ndc_a = pa.truncate() / pa.w;
    let ndc_b = pb.truncate() / pb.w;
    let sa = Pos2::new(
        rect.min.x + (ndc_a.x * 0.5 + 0.5) * rect.width(),
        rect.min.y + (0.5 - ndc_a.y * 0.5) * rect.height(),
    );
    let sb = Pos2::new(
        rect.min.x + (ndc_b.x * 0.5 + 0.5) * rect.width(),
        rect.min.y + (0.5 - ndc_b.y * 0.5) * rect.height(),
    );
    painter.line_segment([sa, sb], stroke);
}

fn draw_axis_indicator_3d(painter: &egui::Painter, rect: Rect, cam: &Camera3D) {
    if rect.width() < 140.0 || rect.height() < 120.0 {
        return;
    }
    let center = Pos2::new(rect.max.x - 46.0, rect.min.y + 46.0);
    let radius = 32.0_f32;

    painter.circle_filled(
        center,
        radius + 6.0,
        theme::OVERLAY_BG,
    );
    painter.circle_stroke(
        center,
        radius + 6.0,
        Stroke::new(1.0_f32, theme::BORDER_SUBTLE),
    );

    let view = cam.view_matrix();
    let mut axes = [
        ("X", Vec3::X, theme::ACCENT_RED),
        ("Y", Vec3::Y, theme::ACCENT_GREEN),
        ("Z", Vec3::Z, theme::ACCENT_BLUE),
    ];
    axes.sort_by(|a, b| {
        let za = view.transform_vector3(a.1).z;
        let zb = view.transform_vector3(b.1).z;
        za.partial_cmp(&zb).unwrap_or(std::cmp::Ordering::Equal)
    });

    for (label, axis, color) in axes {
        let dir = view.transform_vector3(axis);
        let tip = Pos2::new(center.x + dir.x * radius, center.y - dir.y * radius);
        painter.line_segment([center, tip], Stroke::new(2.2_f32, color));
        painter.circle_filled(tip, 6.5, color);
        painter.text(
            tip,
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::monospace(9.5),
            Color32::WHITE,
        );
    }
}

fn draw_grid_2d(painter: &egui::Painter, rect: Rect, cam: &Camera2D, step: f32) {
    let step = step.max(8.0);
    let top_left = viewport_to_world_2d(cam, rect, rect.min);
    let bottom_right = viewport_to_world_2d(cam, rect, rect.max);

    let min_x = top_left.x.min(bottom_right.x);
    let max_x = top_left.x.max(bottom_right.x);
    let min_y = top_left.y.min(bottom_right.y);
    let max_y = top_left.y.max(bottom_right.y);

    // Keep grid lines readable at far zoom-out by stepping up in powers of 2
    let mut eff_step = step;
    while (max_x - min_x) / eff_step > 60.0 {
        eff_step *= 2.0;
    }

    let start_x = (min_x / eff_step).floor() as i32;
    let end_x = (max_x / eff_step).ceil() as i32;
    for ix in start_x..=end_x {
        let wx = ix as f32 * eff_step;
        let p0 = project_world_to_viewport_2d(cam, Vec2::new(wx, min_y), rect);
        let p1 = project_world_to_viewport_2d(cam, Vec2::new(wx, max_y), rect);
        let stroke = if ix == 0 {
            Stroke::new(1.5_f32, theme::GIZMO_GRID_Y)
        } else {
            Stroke::new(1.0_f32, theme::GIZMO_GRID_MINOR)
        };
        painter.line_segment([p0, p1], stroke);
    }

    let start_y = (min_y / eff_step).floor() as i32;
    let end_y = (max_y / eff_step).ceil() as i32;
    for iy in start_y..=end_y {
        let wy = iy as f32 * eff_step;
        let p0 = project_world_to_viewport_2d(cam, Vec2::new(min_x, wy), rect);
        let p1 = project_world_to_viewport_2d(cam, Vec2::new(max_x, wy), rect);
        let stroke = if iy == 0 {
            Stroke::new(1.5_f32, theme::GIZMO_GRID_X)
        } else {
            Stroke::new(1.0_f32, theme::GIZMO_GRID_MINOR)
        };
        painter.line_segment([p0, p1], stroke);
    }
}

/// Draws a Blender / Unity-style glowing orange 3D wireframe outline hugging the selected
/// entity's exact oriented bounding shape (`Cube`, `Plane`, `Sphere`, `Cylinder`, `Capsule`, or GLB).
fn draw_selection_outline_3d(
    painter: &egui::Painter,
    vp: Mat4,
    rect: Rect,
    global: GlobalTransform,
    mesh: &MeshComponent3D,
) {
    let model = global.to_mat4();
    let glow = Stroke::new(4.2_f32, theme::SELECTION_OUTLINE_SOFT);
    let core = Stroke::new(1.8_f32, theme::SELECTION_ORANGE);

    let xform = |p: Vec3| model.transform_point3(p);
    let draw_edge = |a: Vec3, b: Vec3| {
        let wa = xform(a);
        let wb = xform(b);
        draw_clipped_line_3d(painter, vp, rect, wa, wb, glow);
        draw_clipped_line_3d(painter, vp, rect, wa, wb, core);
    };

    let draw_box = |min: Vec3, max: Vec3| {
        let c = [
            Vec3::new(min.x, min.y, min.z),
            Vec3::new(max.x, min.y, min.z),
            Vec3::new(max.x, min.y, max.z),
            Vec3::new(min.x, min.y, max.z),
            Vec3::new(min.x, max.y, min.z),
            Vec3::new(max.x, max.y, min.z),
            Vec3::new(max.x, max.y, max.z),
            Vec3::new(min.x, max.y, max.z),
        ];
        const EDGES: [(usize, usize); 12] = [
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 0),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 4),
            (0, 4),
            (1, 5),
            (2, 6),
            (3, 7),
        ];
        for (i, j) in EDGES {
            draw_edge(c[i], c[j]);
        }
    };

    let draw_ring = |center: Vec3, u: Vec3, v: Vec3, radius: f32, segments: usize| {
        for s in 0..segments {
            let t0 = (s as f32 / segments as f32) * std::f32::consts::TAU;
            let t1 = ((s + 1) as f32 / segments as f32) * std::f32::consts::TAU;
            let p0 = center + (u * t0.cos() + v * t0.sin()) * radius;
            let p1 = center + (u * t1.cos() + v * t1.sin()) * radius;
            draw_edge(p0, p1);
        }
    };

    match mesh.primitive {
        Some(Primitive3D::Cube) => {
            let h = 0.685_f32;
            draw_box(Vec3::splat(-h), Vec3::splat(h));
        }
        Some(Primitive3D::Plane) => {
            let h = 6.02_f32;
            let y = 0.02_f32;
            let c = [
                Vec3::new(-h, y, -h),
                Vec3::new(h, y, -h),
                Vec3::new(h, y, h),
                Vec3::new(-h, y, h),
            ];
            draw_edge(c[0], c[1]);
            draw_edge(c[1], c[2]);
            draw_edge(c[2], c[3]);
            draw_edge(c[3], c[0]);
        }
        Some(Primitive3D::Sphere) => {
            let r = 0.665_f32;
            draw_ring(Vec3::ZERO, Vec3::X, Vec3::Z, r, 28);
            draw_ring(Vec3::ZERO, Vec3::X, Vec3::Y, r, 28);
            draw_ring(Vec3::ZERO, Vec3::Z, Vec3::Y, r, 28);
        }
        Some(Primitive3D::Cylinder) => {
            let r = 0.56_f32;
            let hh = 0.76_f32;
            draw_ring(Vec3::new(0.0, hh, 0.0), Vec3::X, Vec3::Z, r, 24);
            draw_ring(Vec3::new(0.0, -hh, 0.0), Vec3::X, Vec3::Z, r, 24);
            for (sx, sz) in [(r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)] {
                draw_edge(Vec3::new(sx, -hh, sz), Vec3::new(sx, hh, sz));
            }
        }
        Some(Primitive3D::Capsule) => {
            let r = 0.46_f32;
            let cy = 0.425_f32;
            draw_ring(Vec3::new(0.0, cy, 0.0), Vec3::X, Vec3::Z, r, 22);
            draw_ring(Vec3::new(0.0, -cy, 0.0), Vec3::X, Vec3::Z, r, 22);
            draw_ring(Vec3::new(0.0, cy, 0.0), Vec3::X, Vec3::Y, r, 20);
            draw_ring(Vec3::new(0.0, -cy, 0.0), Vec3::Z, Vec3::Y, r, 20);
            for (sx, sz) in [(r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)] {
                draw_edge(Vec3::new(sx, -cy, sz), Vec3::new(sx, cy, sz));
            }
        }
        None => {
            // Imported glTF / GLB model (e.g., Golden Pyramid sitting on Y = 0..1.25)
            draw_box(Vec3::new(-0.72, -0.02, -0.72), Vec3::new(0.72, 1.28, 0.72));
        }
    }
}

fn interact_3d_gizmo_and_picking(
    ui: &egui::Ui,
    painter: &egui::Painter,
    rect: Rect,
    response: &egui::Response,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    cam: &Camera3D,
) {
    let vp = cam.view_projection_matrix();
    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
    let primary_down = ui.input(|i| i.pointer.primary_down());
    let primary_released = ui.input(|i| i.pointer.primary_released());

    let mut hovered_axis: Option<(GizmoAxis, EguiVec2, f32)> = None;

    if let Some(selected) = ui_state.selected_entity {
        if scene.world.is_alive(selected) {
            if let Some(global) = scene.world.get_component::<GlobalTransform>(selected).copied() {
                // Draw Blender / Unity-style glowing orange 3D wireframe selection outline
                if let Some(mesh_desc) = scene.world.get_component::<MeshComponent3D>(selected) {
                    if mesh_desc.visible {
                        draw_selection_outline_3d(painter, vp, rect, global, mesh_desc);
                    }
                }

                let world_pos = global.translation();
                let dist = (cam.position() - world_pos).length().max(0.8);
                let gizmo_len = (dist * 0.17).clamp(0.45, 6.0);

                if let Some((origin_2d, _)) = project_world_to_viewport_3d(vp, world_pos, rect) {
                    // Subtle selection ring around origin
                    painter.circle_stroke(
                        origin_2d,
                        10.0,
                        Stroke::new(1.5_f32, theme::GIZMO_RING),
                    );

                    let active_axis = ui_state.gizmo_drag.as_ref().map(|d| d.axis);
                    let axes = [
                        (GizmoAxis::X, Vec3::X, theme::ACCENT_RED),
                        (GizmoAxis::Y, Vec3::Y, theme::ACCENT_GREEN),
                        (GizmoAxis::Z, Vec3::Z, theme::ACCENT_BLUE),
                    ];

                    match ui_state.active_tool {
                        EditorTool::Pan => {}
                        EditorTool::Move | EditorTool::Scale => {
                            let is_scale = ui_state.active_tool == EditorTool::Scale;
                            let mut best_dist = 14.0_f32;

                            // Uniform center handle for Scale tool
                            if is_scale {
                                if let Some(mouse) = pointer_pos {
                                    let d = mouse.distance(origin_2d);
                                    if d < 12.0 {
                                        hovered_axis = Some((
                                            GizmoAxis::Uniform,
                                            EguiVec2::new(1.0, -1.0).normalized(),
                                            gizmo_len / 70.0,
                                        ));
                                        best_dist = 0.0;
                                    }
                                }
                            }

                            for (axis, dir, base_color) in axes {
                                let Some((tip_2d, _)) = project_world_to_viewport_3d(
                                    vp,
                                    world_pos + dir * gizmo_len,
                                    rect,
                                ) else {
                                    continue;
                                };
                                let seg_vec = tip_2d - origin_2d;
                                let seg_len = seg_vec.length().max(1.0);
                                let screen_dir = seg_vec / seg_len;
                                let world_per_px = gizmo_len / seg_len;

                                if let Some(mouse) = pointer_pos {
                                    let d = point_to_segment_distance(mouse, origin_2d, tip_2d);
                                    if d < best_dist {
                                        best_dist = d;
                                        hovered_axis = Some((axis, screen_dir, world_per_px));
                                    }
                                }

                                let is_hot = active_axis == Some(axis)
                                    || (active_axis.is_none()
                                        && hovered_axis.is_some_and(|h| h.0 == axis));
                                let color = if is_hot {
                                    theme::GIZMO_HOT
                                } else {
                                    base_color
                                };
                                let width = if is_hot { 3.5_f32 } else { 2.4_f32 };
                                painter.line_segment([origin_2d, tip_2d], Stroke::new(width, color));

                                if is_scale {
                                    let box_rect = Rect::from_center_size(
                                        tip_2d,
                                        EguiVec2::splat(if is_hot { 10.0 } else { 8.0 }),
                                    );
                                    painter.rect_filled(box_rect, 1.5, color);
                                } else {
                                    draw_arrowhead(painter, tip_2d, screen_dir, color, 9.0);
                                }
                            }

                            if is_scale {
                                let hot = active_axis == Some(GizmoAxis::Uniform)
                                    || hovered_axis.is_some_and(|h| h.0 == GizmoAxis::Uniform);
                                painter.rect_filled(
                                    Rect::from_center_size(origin_2d, EguiVec2::splat(10.0)),
                                    2.0,
                                    if hot {
                                        theme::GIZMO_HOT
                                    } else {
                                        Color32::WHITE
                                    },
                                );
                            }
                        }
                        EditorTool::Rotate => {
                            let ring_r = gizmo_len * 0.92;
                            let mut best_dist = 13.0_f32;
                            let rings = [
                                (GizmoAxis::X, Vec3::Y, Vec3::Z, theme::ACCENT_RED),
                                (GizmoAxis::Y, Vec3::X, Vec3::Z, theme::ACCENT_GREEN),
                                (GizmoAxis::Z, Vec3::X, Vec3::Y, theme::ACCENT_BLUE),
                            ];

                            for (axis, u, v, base_color) in rings {
                                let steps = 36usize;
                                let mut pts = Vec::with_capacity(steps + 1);
                                for s in 0..=steps {
                                    let theta = (s as f32 / steps as f32) * std::f32::consts::TAU;
                                    let p = world_pos + (u * theta.cos() + v * theta.sin()) * ring_r;
                                    if let Some((sp, _)) = project_world_to_viewport_3d(vp, p, rect) {
                                        pts.push(sp);
                                    }
                                }
                                if let Some(mouse) = pointer_pos {
                                    for w in pts.windows(2) {
                                        let d = point_to_segment_distance(mouse, w[0], w[1]);
                                        if d < best_dist {
                                            best_dist = d;
                                            hovered_axis = Some((axis, EguiVec2::new(1.0, 0.0), 0.012));
                                        }
                                    }
                                }
                                let is_hot = active_axis == Some(axis)
                                    || (active_axis.is_none()
                                        && hovered_axis.is_some_and(|h| h.0 == axis));
                                let color = if is_hot {
                                    theme::GIZMO_HOT
                                } else {
                                    base_color
                                };
                                let width = if is_hot { 3.2_f32 } else { 2.0_f32 };
                                for w in pts.windows(2) {
                                    painter.line_segment([w[0], w[1]], Stroke::new(width, color));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Begin gizmo drag or pick object on left press inside viewport
    if response.hovered() && primary_pressed {
        if let Some(mouse) = pointer_pos {
            if let (Some(entity), Some((axis, screen_axis, world_per_pixel))) =
                (ui_state.selected_entity, hovered_axis)
            {
                if let (Some(local), Some(global)) = (
                    scene.world.get_component::<Transform>(entity).copied(),
                    scene.world.get_component::<GlobalTransform>(entity).copied(),
                ) {
                    ui_state.push_action(EditorAction::PushUndoSnapshot(format!(
                        "{} Entity",
                        ui_state.active_tool.label()
                    )));
                    ui_state.gizmo_drag = Some(ActiveGizmoDrag {
                        entity,
                        tool: ui_state.active_tool,
                        axis,
                        start_mouse: mouse,
                        start_local: local,
                        start_world_pos: global.translation(),
                        screen_axis,
                        world_per_pixel,
                    });
                }
            } else if rect.contains(mouse) {
                ui_state.selected_entity = pick_entity_3d(scene, cam, rect, mouse);
            }
        }
    }

    // Update active 3D gizmo drag
    if primary_down {
        if let (Some(drag), Some(mouse)) = (ui_state.gizmo_drag.clone(), pointer_pos) {
            if scene.world.is_alive(drag.entity) {
                let mouse_delta = mouse - drag.start_mouse;
                let mut next = drag.start_local;
                let snap = ui_state.grid_snap_enabled;
                let snap_3d = ui_state.grid_snap_3d;

                match drag.tool {
                    EditorTool::Pan => {}
                    EditorTool::Move => {
                        let amount = mouse_delta.dot(drag.screen_axis) * drag.world_per_pixel;
                        let world_delta = match drag.axis {
                            GizmoAxis::X => Vec3::X * amount,
                            GizmoAxis::Y => Vec3::Y * amount,
                            GizmoAxis::Z => Vec3::Z * amount,
                            _ => Vec3::ZERO,
                        };
                        let local_delta = world_delta_to_local(scene, drag.entity, world_delta);
                        next.translation = drag.start_local.translation + local_delta;
                        if snap {
                            next.translation = Vec3::new(
                                snap_value(next.translation.x, snap_3d),
                                snap_value(next.translation.y, snap_3d),
                                snap_value(next.translation.z, snap_3d),
                            );
                        }
                    }
                    EditorTool::Rotate => {
                        let raw_rad = (mouse_delta.x - mouse_delta.y) * 0.012;
                        let angle = if snap {
                            let step_rad = 15.0_f32.to_radians();
                            snap_value(raw_rad, step_rad)
                        } else {
                            raw_rad
                        };
                        let rot_delta = match drag.axis {
                            GizmoAxis::X => Quat::from_rotation_x(angle),
                            GizmoAxis::Y => Quat::from_rotation_y(angle),
                            GizmoAxis::Z => Quat::from_rotation_z(angle),
                            _ => Quat::IDENTITY,
                        };
                        next.rotation = (rot_delta * drag.start_local.rotation).normalize();
                    }
                    EditorTool::Scale => {
                        let amount = mouse_delta.dot(drag.screen_axis) * drag.world_per_pixel;
                        let mut scale = drag.start_local.scale;
                        match drag.axis {
                            GizmoAxis::X => scale.x = (scale.x + amount).max(0.05),
                            GizmoAxis::Y => scale.y = (scale.y + amount).max(0.05),
                            GizmoAxis::Z => scale.z = (scale.z + amount).max(0.05),
                            GizmoAxis::Uniform => {
                                let factor = (1.0 + (mouse_delta.x - mouse_delta.y) * 0.008).max(0.05);
                                scale = (scale * factor).max(Vec3::splat(0.05));
                            }
                            GizmoAxis::FreeXY => {}
                        }
                        if snap {
                            scale = Vec3::new(
                                snap_value(scale.x, snap_3d).max(0.05),
                                snap_value(scale.y, snap_3d).max(0.05),
                                snap_value(scale.z, snap_3d).max(0.05),
                            );
                        }
                        next.scale = scale;
                    }
                }

                scene.world.insert_component(drag.entity, next);
                scene.update_global_transforms();
                ui_state.push_action(EditorAction::SyncPhysicsFromEntity(drag.entity));
            }
        }
    }

    if primary_released {
        ui_state.gizmo_drag = None;
    }
}

fn interact_2d_gizmo_and_picking(
    ui: &egui::Ui,
    painter: &egui::Painter,
    rect: Rect,
    response: &egui::Response,
    ui_state: &mut EditorUiState,
    scene: &mut Scene,
    cam: &Camera2D,
) {
    let pointer_pos = ui.input(|i| i.pointer.hover_pos());
    let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
    let primary_down = ui.input(|i| i.pointer.primary_down());
    let primary_released = ui.input(|i| i.pointer.primary_released());

    let mut hovered_axis: Option<(GizmoAxis, EguiVec2, f32)> = None;

    if let Some(selected) = ui_state.selected_entity {
        if scene.world.is_alive(selected) {
            if let Some(global) = scene.world.get_component::<GlobalTransform>(selected).copied() {
                let pos_2d = Vec2::new(global.translation().x, global.translation().y);
                let origin_px = project_world_to_viewport_2d(cam, pos_2d, rect);

                // Draw Blender/Unity-style glowing orange bounding outline + corner handles for 2D Sprites
                if let Some(sprite) = scene.world.get_component::<SpriteComponent2D>(selected) {
                    let half = sprite.size * Vec2::new(global.scale().x.abs(), global.scale().y.abs()) * 0.5;
                    let tl = project_world_to_viewport_2d(cam, pos_2d + Vec2::new(-half.x, half.y), rect);
                    let br = project_world_to_viewport_2d(cam, pos_2d + Vec2::new(half.x, -half.y), rect);
                    let sel_rect = Rect::from_two_pos(tl, br);
                    painter.rect_stroke(
                        sel_rect,
                        2.0,
                        Stroke::new(4.0_f32, theme::SELECTION_OUTLINE_SOFT),
                        egui::StrokeKind::Outside,
                    );
                    painter.rect_stroke(
                        sel_rect,
                        2.0,
                        Stroke::new(1.8_f32, theme::SELECTION_ORANGE),
                        egui::StrokeKind::Outside,
                    );
                    for corner in [
                        sel_rect.left_top(),
                        sel_rect.right_top(),
                        sel_rect.right_bottom(),
                        sel_rect.left_bottom(),
                    ] {
                        painter.rect_filled(
                            Rect::from_center_size(corner, EguiVec2::splat(6.0)),
                            1.0,
                            theme::SELECTION_ORANGE,
                        );
                    }
                }

                let world_per_px = 1.0 / cam.zoom.max(0.05);
                let handle_px = 58.0_f32;
                let active_axis = ui_state.gizmo_drag.as_ref().map(|d| d.axis);

                match ui_state.active_tool {
                    EditorTool::Pan => {}
                    EditorTool::Move | EditorTool::Scale => {
                        let is_scale = ui_state.active_tool == EditorTool::Scale;
                        let tip_x = origin_px + EguiVec2::new(handle_px, 0.0);
                        let tip_y = origin_px + EguiVec2::new(0.0, -handle_px);

                        if let Some(mouse) = pointer_pos {
                            if mouse.distance(origin_px) < 11.0 {
                                hovered_axis = Some((
                                    if is_scale {
                                        GizmoAxis::Uniform
                                    } else {
                                        GizmoAxis::FreeXY
                                    },
                                    EguiVec2::new(1.0, 0.0),
                                    world_per_px,
                                ));
                            } else if point_to_segment_distance(mouse, origin_px, tip_x) < 12.0 {
                                hovered_axis = Some((GizmoAxis::X, EguiVec2::new(1.0, 0.0), world_per_px));
                            } else if point_to_segment_distance(mouse, origin_px, tip_y) < 12.0 {
                                hovered_axis = Some((GizmoAxis::Y, EguiVec2::new(0.0, -1.0), world_per_px));
                            }
                        }

                        for (axis, tip, dir, base_col) in [
                            (GizmoAxis::X, tip_x, EguiVec2::new(1.0, 0.0), theme::ACCENT_RED),
                            (GizmoAxis::Y, tip_y, EguiVec2::new(0.0, -1.0), theme::ACCENT_GREEN),
                        ] {
                            let hot = active_axis == Some(axis)
                                || (active_axis.is_none() && hovered_axis.is_some_and(|h| h.0 == axis));
                            let col = if hot { theme::GIZMO_HOT } else { base_col };
                            painter.line_segment(
                                [origin_px, tip],
                                Stroke::new(if hot { 3.2_f32 } else { 2.4_f32 }, col),
                            );
                            if is_scale {
                                painter.rect_filled(Rect::from_center_size(tip, EguiVec2::splat(9.0)), 1.5, col);
                            } else {
                                draw_arrowhead(painter, tip, dir, col, 9.0);
                            }
                        }

                        let center_axis = if is_scale {
                            GizmoAxis::Uniform
                        } else {
                            GizmoAxis::FreeXY
                        };
                        let center_hot = active_axis == Some(center_axis)
                            || hovered_axis.is_some_and(|h| h.0 == center_axis);
                        painter.rect_filled(
                            Rect::from_center_size(origin_px, EguiVec2::splat(11.0)),
                            2.0,
                            if center_hot {
                                theme::GIZMO_HOT
                            } else {
                                Color32::WHITE
                            },
                        );
                    }
                    EditorTool::Rotate => {
                        let ring_r = 52.0_f32;
                        if let Some(mouse) = pointer_pos {
                            if (mouse.distance(origin_px) - ring_r).abs() < 12.0 {
                                hovered_axis = Some((GizmoAxis::Z, EguiVec2::new(1.0, 0.0), 0.015));
                            }
                        }
                        let hot = active_axis == Some(GizmoAxis::Z)
                            || hovered_axis.is_some_and(|h| h.0 == GizmoAxis::Z);
                        painter.circle_stroke(
                            origin_px,
                            ring_r,
                            Stroke::new(
                                if hot { 3.2_f32 } else { 2.2_f32 },
                                if hot {
                                    theme::GIZMO_HOT
                                } else {
                                    theme::ACCENT_BLUE
                                },
                            ),
                        );
                    }
                }
            }
        }
    }

    if response.hovered() && primary_pressed {
        if let Some(mouse) = pointer_pos {
            if let (Some(entity), Some((axis, screen_axis, world_per_pixel))) =
                (ui_state.selected_entity, hovered_axis)
            {
                if let (Some(local), Some(global)) = (
                    scene.world.get_component::<Transform>(entity).copied(),
                    scene.world.get_component::<GlobalTransform>(entity).copied(),
                ) {
                    ui_state.push_action(EditorAction::PushUndoSnapshot(format!(
                        "{} 2D Entity",
                        ui_state.active_tool.label()
                    )));
                    ui_state.gizmo_drag = Some(ActiveGizmoDrag {
                        entity,
                        tool: ui_state.active_tool,
                        axis,
                        start_mouse: mouse,
                        start_local: local,
                        start_world_pos: global.translation(),
                        screen_axis,
                        world_per_pixel,
                    });
                }
            } else if rect.contains(mouse) {
                ui_state.selected_entity = pick_entity_2d(scene, cam, rect, mouse);
            }
        }
    }

    if primary_down {
        if let (Some(drag), Some(mouse)) = (ui_state.gizmo_drag.clone(), pointer_pos) {
            if scene.world.is_alive(drag.entity) {
                let mouse_delta = mouse - drag.start_mouse;
                let mut next = drag.start_local;
                let snap = ui_state.grid_snap_enabled;
                let snap_2d = ui_state.grid_snap_2d;

                match drag.tool {
                    EditorTool::Pan => {}
                    EditorTool::Move => {
                        let start_w = viewport_to_world_2d(cam, rect, drag.start_mouse);
                        let curr_w = viewport_to_world_2d(cam, rect, mouse);
                        let delta_w = curr_w - start_w;
                        match drag.axis {
                            GizmoAxis::X => next.translation.x = drag.start_local.translation.x + delta_w.x,
                            GizmoAxis::Y => next.translation.y = drag.start_local.translation.y + delta_w.y,
                            GizmoAxis::FreeXY => {
                                next.translation.x = drag.start_local.translation.x + delta_w.x;
                                next.translation.y = drag.start_local.translation.y + delta_w.y;
                            }
                            _ => {}
                        }
                        if snap {
                            next.translation.x = snap_value(next.translation.x, snap_2d);
                            next.translation.y = snap_value(next.translation.y, snap_2d);
                        }
                    }
                    EditorTool::Rotate => {
                        let origin_px = project_world_to_viewport_2d(
                            cam,
                            Vec2::new(drag.start_world_pos.x, drag.start_world_pos.y),
                            rect,
                        );
                        let a0 = (drag.start_mouse.y - origin_px.y)
                            .atan2(drag.start_mouse.x - origin_px.x);
                        let a1 = (mouse.y - origin_px.y).atan2(mouse.x - origin_px.x);
                        let mut delta_rad = -(a1 - a0);
                        if snap {
                            delta_rad = snap_value(delta_rad, 15.0_f32.to_radians());
                        }
                        next.rotation = (Quat::from_rotation_z(delta_rad) * drag.start_local.rotation)
                            .normalize();
                    }
                    EditorTool::Scale => {
                        let mut scale = drag.start_local.scale;
                        match drag.axis {
                            GizmoAxis::X => scale.x = (scale.x + mouse_delta.x * 0.01).max(0.05),
                            GizmoAxis::Y => scale.y = (scale.y - mouse_delta.y * 0.01).max(0.05),
                            GizmoAxis::Uniform => {
                                let factor = (1.0 + (mouse_delta.x - mouse_delta.y) * 0.008).max(0.05);
                                scale.x = (scale.x * factor).max(0.05);
                                scale.y = (scale.y * factor).max(0.05);
                            }
                            _ => {}
                        }
                        next.scale = scale;
                    }
                }

                scene.world.insert_component(drag.entity, next);
                scene.update_global_transforms();
                ui_state.push_action(EditorAction::SyncPhysicsFromEntity(drag.entity));
            }
        }
    }

    if primary_released {
        ui_state.gizmo_drag = None;
    }
}

fn world_delta_to_local(scene: &Scene, entity: Entity, world_delta: Vec3) -> Vec3 {
    if let Some(parent) = scene.world.get_component::<Parent>(entity) {
        if let Some(parent_global) = scene.world.get_component::<GlobalTransform>(parent.0) {
            let inv_rot = parent_global.rotation().inverse();
            let rotated = inv_rot * world_delta;
            let ps = parent_global.scale();
            return Vec3::new(
                if ps.x.abs() > 1e-4 { rotated.x / ps.x } else { rotated.x },
                if ps.y.abs() > 1e-4 { rotated.y / ps.y } else { rotated.y },
                if ps.z.abs() > 1e-4 { rotated.z / ps.z } else { rotated.z },
            );
        }
    }
    world_delta
}

fn draw_arrowhead(
    painter: &egui::Painter,
    tip: Pos2,
    dir: EguiVec2,
    color: Color32,
    size: f32,
) {
    let perp = EguiVec2::new(-dir.y, dir.x);
    let p1 = tip - dir * size + perp * (size * 0.45);
    let p2 = tip - dir * size - perp * (size * 0.45);
    painter.add(egui::Shape::convex_polygon(
        vec![tip, p1, p2],
        color,
        Stroke::NONE,
    ));
}

#[cfg(test)]
mod tests {
    use rustforge_scene::GameObjectKind;

    use super::*;

    #[test]
    fn ray_sphere_and_plane_intersections_work_accurately() {
        let hit = intersect_ray_sphere(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z, Vec3::ZERO, 1.0);
        assert!(hit.is_some_and(|t| (t - 4.0).abs() < 1e-4));

        let miss = intersect_ray_sphere(Vec3::new(0.0, 3.0, 5.0), Vec3::NEG_Z, Vec3::ZERO, 1.0);
        assert!(miss.is_none());

        let floor = intersect_ray_plane_y(
            Vec3::new(2.0, 4.0, 0.0),
            Vec3::new(0.0, -1.0, 0.0),
            0.0,
        );
        assert_eq!(floor, Some(Vec3::new(2.0, 0.0, 0.0)));
    }

    #[test]
    fn picks_3d_cube_at_viewport_center() {
        let mut scene = Scene::new("Pick3D", WorkspaceMode::Mode3D);
        let cube = scene.create_object("Center Cube", GameObjectKind::Cube3D);
        scene.update_global_transforms();

        let cam = Camera3D::from_orbit(Vec3::ZERO, 5.0, 0.0, 0.0, 16.0 / 9.0);
        let rect = Rect::from_min_size(Pos2::ZERO, EguiVec2::new(800.0, 450.0));
        let picked = pick_entity_3d(&scene, &cam, rect, rect.center());
        assert_eq!(picked, Some(cube));
    }

    #[test]
    fn picks_topmost_2d_sprite_by_sorting_layer() {
        let mut scene = Scene::new("Pick2D", WorkspaceMode::Mode2D);
        let back = scene.create_object("Back", GameObjectKind::Sprite2D);
        scene.world.insert_component(
            back,
            SpriteComponent2D {
                sorting_layer: 0,
                z_order: 0,
                ..SpriteComponent2D::default()
            },
        );
        let front = scene.create_object("Front", GameObjectKind::Sprite2D);
        scene.world.insert_component(
            front,
            SpriteComponent2D {
                sorting_layer: 2,
                z_order: 5,
                ..SpriteComponent2D::default()
            },
        );
        scene.update_global_transforms();

        let cam = Camera2D::new(800.0, 600.0);
        let rect = Rect::from_min_size(Pos2::ZERO, EguiVec2::new(800.0, 600.0));
        let picked = pick_entity_2d(&scene, &cam, rect, rect.center());
        assert_eq!(picked, Some(front));
    }

    #[test]
    fn snaps_values_to_grid_step() {
        assert!((snap_value(1.37, 0.5) - 1.5).abs() < 1e-4);
        assert!((snap_value(42.0, 48.0) - 48.0).abs() < 1e-4);
    }
}
