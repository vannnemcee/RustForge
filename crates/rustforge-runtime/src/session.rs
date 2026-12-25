//! Isolated Play / Pause / Resume / Stop game runtime session keeping editor scene
//! state strictly separated from live gameplay physics, input, and animation mutations.

use std::collections::HashMap;
use std::path::Path;

use rustforge_animation::{SkeletalAnimator, Skeleton, SpriteAnimator};
use rustforge_core::{Quat, Transform, Vec2, Vec3, WorkspaceMode};
use rustforge_input::{InputState, KeyCode};
use rustforge_physics_2d::{Collider2D, CollisionEvent2D, PhysicsWorld2D, RigidBody2D};
use rustforge_physics_3d::{Collider3D, PhysicsWorld3D, RigidBody3D};
use rustforge_renderer_2d::Tilemap2D;
use rustforge_scene::{Active, Entity, Name, Scene, SceneDocument, ScriptComponent, Tag};
use rustforge_script::{EntityScriptState, ScriptCommand, ScriptHostView, ScriptInstance};
use tracing::{error, info, warn};

use crate::error::RuntimeResult;

/// Default 2D physics pixel-to-meter scale matching the editor sandbox.
pub const DEFAULT_PIXELS_PER_METER: f32 = 64.0;
const FIXED_TIMESTEP_SECONDS: f32 = 1.0 / 60.0;
const MAX_FIXED_STEPS_PER_FRAME: u32 = 5;

/// Execution lifecycle state of [`GameRuntime`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RuntimeState {
    /// No runtime session active; the editor is in standard editing mode.
    #[default]
    Stopped,
    /// Runtime session active and stepping input, physics, and animations.
    Running,
    /// Runtime session active but simulation frozen, preserving live runtime state.
    Paused,
}

impl RuntimeState {
    /// Compact UI badge text.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stopped => "EDIT",
            Self::Running => "PLAY",
            Self::Paused => "PAUSED",
        }
    }
}

/// Per-frame gameplay input snapshot consumed by [`GameRuntime::step`].
#[derive(Debug, Clone, Copy, Default)]
pub struct RuntimeInput {
    /// Horizontal movement axis (`-1.0..=1.0`, e.g., `A`/`D`).
    pub move_x: f32,
    /// Vertical movement axis (`-1.0..=1.0`, e.g., `S`/`W`).
    pub move_y: f32,
    /// `true` on the frame the jump/action button (`Space`) was pressed.
    pub jump_just_pressed: bool,
}

impl RuntimeInput {
    /// Extracts standard gameplay input from a live [`InputState`].
    #[must_use]
    pub fn from_input_state(input: &InputState) -> Self {
        Self {
            move_x: input.key_axis(KeyCode::A, KeyCode::D),
            move_y: input.key_axis(KeyCode::S, KeyCode::W),
            jump_just_pressed: input.is_key_just_pressed(KeyCode::Space),
        }
    }
}

/// Events and telemetry reported after a single [`GameRuntime::step`] call.
#[derive(Debug, Clone, Copy, Default)]
pub struct RuntimeStepReport {
    /// Number of deterministic 60 Hz physics ticks executed this frame.
    pub fixed_steps: u32,
    /// Cumulative simulated runtime seconds.
    pub elapsed_seconds: f32,
    /// `true` if a 2D jump impulse was fired this frame.
    pub jumped_2d: bool,
    /// World position of a 2D jump burst, if triggered.
    pub jump_2d_pos: Option<Vec2>,
    /// World position of a 2D landing collision burst, if triggered.
    pub landed_2d_pos: Option<Vec2>,
    /// `true` if a 3D bounce impulse was fired this frame.
    pub bounced_3d: bool,
}

/// Isolated runtime session managing a cloned [`Scene`], independent Rapier2D & Rapier3D
/// physics worlds, fixed-step simulation clock, input processing, and clean restoration
/// of the untouched original editor [`SceneDocument`] upon [`Self::stop`].
pub struct GameRuntime {
    state: RuntimeState,
    editor_snapshot: Option<SceneDocument>,
    editor_selected_name: Option<String>,
    runtime_scene: Option<Scene>,
    physics_2d: PhysicsWorld2D,
    physics_3d: PhysicsWorld3D,
    slime_entity: Option<Entity>,
    ball_3d_entity: Option<Entity>,
    scripts: HashMap<Entity, ScriptInstance>,
    elapsed_seconds: f32,
    fixed_accumulator: f32,
    total_fixed_ticks: u64,
    frames_simulated: u64,
}

impl Default for GameRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl GameRuntime {
    /// Creates an idle (`Stopped`) [`GameRuntime`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: RuntimeState::Stopped,
            editor_snapshot: None,
            editor_selected_name: None,
            runtime_scene: None,
            physics_2d: PhysicsWorld2D::new(Vec2::new(0.0, -14.0), DEFAULT_PIXELS_PER_METER),
            physics_3d: PhysicsWorld3D::default(),
            slime_entity: None,
            ball_3d_entity: None,
            scripts: HashMap::new(),
            elapsed_seconds: 0.0,
            fixed_accumulator: 0.0,
            total_fixed_ticks: 0,
            frames_simulated: 0,
        }
    }

    /// Starts an isolated Play Mode session by cloning `editor_scene` into a fresh runtime
    /// [`Scene`] and initializing dedicated Rapier2D and Rapier3D physics worlds.
    ///
    /// If already [`RuntimeState::Paused`], resumes the existing runtime session without
    /// discarding in-flight gameplay state.
    ///
    /// # Errors
    ///
    /// Returns [`crate::RuntimeError::SceneSnapshot`] if scene cloning fails.
    pub fn play(
        &mut self,
        editor_scene: &Scene,
        editor_selected_name: Option<String>,
        tilemap_2d: &Tilemap2D,
    ) -> RuntimeResult<()> {
        if self.state == RuntimeState::Paused {
            self.resume();
            return Ok(());
        }
        if self.state == RuntimeState::Running {
            return Ok(());
        }

        let snapshot = editor_scene.to_document();
        let mut cloned = Scene::from_document(&snapshot)?;
        cloned.update_global_transforms();

        self.editor_snapshot = Some(snapshot);
        self.editor_selected_name = editor_selected_name;
        self.runtime_scene = Some(cloned);
        self.elapsed_seconds = 0.0;
        self.fixed_accumulator = 0.0;
        self.total_fixed_ticks = 0;
        self.frames_simulated = 0;
        self.rebuild_physics_worlds(tilemap_2d);
        self.state = RuntimeState::Running;

        info!(
            entities = self.runtime_scene.as_ref().map_or(0, Scene::entity_count),
            physics_2d = self.physics_2d.body_count(),
            physics_3d = self.physics_3d.body_count(),
            "Started isolated GameRuntime Play Mode session"
        );
        Ok(())
    }

    /// Pauses an active [`RuntimeState::Running`] session while preserving all runtime state.
    pub fn pause(&mut self) -> bool {
        if self.state == RuntimeState::Running {
            self.state = RuntimeState::Paused;
            info!(
                elapsed_secs = format_args!("{:.2}", self.elapsed_seconds),
                "Paused GameRuntime session"
            );
            true
        } else {
            false
        }
    }

    /// Resumes a [`RuntimeState::Paused`] runtime session.
    pub fn resume(&mut self) -> bool {
        if self.state == RuntimeState::Paused {
            self.state = RuntimeState::Running;
            info!("Resumed GameRuntime session");
            true
        } else {
            false
        }
    }

    /// Stops the active runtime session, releases all runtime scene & physics resources,
    /// and returns the untouched pre-Play editor [`SceneDocument`] and selection name.
    pub fn stop(&mut self) -> Option<(SceneDocument, Option<String>)> {
        if self.state == RuntimeState::Stopped {
            return None;
        }
        let restored_doc = self.editor_snapshot.take();
        let restored_sel = self.editor_selected_name.take();
        let frames = self.frames_simulated;
        let elapsed = self.elapsed_seconds;

        self.runtime_scene = None;
        self.scripts.clear();
        self.physics_2d = PhysicsWorld2D::new(Vec2::new(0.0, -14.0), DEFAULT_PIXELS_PER_METER);
        self.physics_3d = PhysicsWorld3D::default();
        self.slime_entity = None;
        self.ball_3d_entity = None;
        self.elapsed_seconds = 0.0;
        self.fixed_accumulator = 0.0;
        self.state = RuntimeState::Stopped;

        info!(
            frames_simulated = frames,
            elapsed_secs = format_args!("{elapsed:.2}"),
            "Stopped GameRuntime session and restored original editor scene"
        );
        restored_doc.map(|doc| (doc, restored_sel))
    }

    /// Steps runtime gameplay input, fixed-timestep physics, and animations by `dt` seconds.
    ///
    /// Does nothing when [`Self::state`] is [`RuntimeState::Stopped`] or [`RuntimeState::Paused`].
    pub fn step(
        &mut self,
        dt: f32,
        input: RuntimeInput,
        workspace: WorkspaceMode,
    ) -> RuntimeStepReport {
        let mut report = RuntimeStepReport {
            elapsed_seconds: self.elapsed_seconds,
            ..RuntimeStepReport::default()
        };

        if self.state != RuntimeState::Running || self.runtime_scene.is_none() {
            return report;
        }

        let clamped_dt = dt.clamp(0.0, 0.1);
        self.elapsed_seconds += clamped_dt;
        self.frames_simulated = self.frames_simulated.saturating_add(1);
        self.fixed_accumulator += clamped_dt;

        let mut steps = 0u32;
        while self.fixed_accumulator >= FIXED_TIMESTEP_SECONDS && steps < MAX_FIXED_STEPS_PER_FRAME
        {
            self.fixed_accumulator -= FIXED_TIMESTEP_SECONDS;
            self.total_fixed_ticks = self.total_fixed_ticks.saturating_add(1);
            steps += 1;
        }
        report.fixed_steps = steps;
        report.elapsed_seconds = self.elapsed_seconds;

        // Route gameplay jump/bounce impulse
        if input.jump_just_pressed {
            match workspace {
                WorkspaceMode::Mode2D => {
                    if let Some(pos) = self.trigger_2d_jump(input.move_x) {
                        report.jumped_2d = true;
                        report.jump_2d_pos = Some(pos);
                    }
                }
                WorkspaceMode::Mode3D => {
                    if self.trigger_3d_bounce() {
                        report.bounced_3d = true;
                    }
                }
            }
        }

        let Some(scene) = self.runtime_scene.as_mut() else {
            return report;
        };

        match workspace {
            WorkspaceMode::Mode2D => {
                // Smooth horizontal movement steering in 2D Play Mode
                if let Some(slime) = self.slime_entity {
                    if input.move_x.abs() > 0.05 {
                        self.physics_2d
                            .apply_impulse(slime, Vec2::new(input.move_x * 16.0 * clamped_dt * 60.0, 0.0));
                    }
                }
                for _ in 0..steps {
                    self.physics_2d.step(FIXED_TIMESTEP_SECONDS);
                    if let Some(slime) = self.slime_entity {
                        let hit_ground = self.physics_2d.collision_events().iter().any(|ev| {
                            matches!(
                                ev,
                                CollisionEvent2D::Started { entity_a, entity_b }
                                    if *entity_a == slime || *entity_b == slime
                            )
                        });
                        if hit_ground {
                            if let Some((pos, _)) = self.physics_2d.body_pose(slime) {
                                report.landed_2d_pos = Some(pos);
                            }
                        }
                    }
                }
                self.physics_2d.sync_to_world(&mut scene.world);

                for (_, animator) in scene.world.query_mut::<SpriteAnimator>() {
                    let _ = animator.tick(clamped_dt);
                }
            }
            WorkspaceMode::Mode3D => {
                for _ in 0..steps {
                    self.physics_3d.step(FIXED_TIMESTEP_SECONDS);
                }
                self.physics_3d.sync_to_world(&mut scene.world);

                for (_, animator) in scene.world.query_mut::<SkeletalAnimator>() {
                    animator.tick(clamped_dt);
                }
                let skel_poses: Vec<(Entity, Transform)> = scene
                    .world
                    .query_two::<Skeleton, SkeletalAnimator>()
                    .into_iter()
                    .filter_map(|(entity, skeleton, animator)| {
                        animator
                            .sample_local_poses(skeleton)
                            .first()
                            .copied()
                            .map(|root_pose| (entity, root_pose))
                    })
                    .collect();
                for (entity, pose) in skel_poses {
                    scene.world.insert_component(entity, pose);
                }
            }
        }

        scene.update_global_transforms();
        report
    }

    /// Loads, compiles, and runs `on_start()` for every enabled [`ScriptComponent`] in the
    /// active runtime scene, resolving script paths relative to `project_root`.
    ///
    /// Returns any load/compile/runtime error strings encountered (and logs them via `tracing`).
    pub fn load_project_scripts(&mut self, project_root: &Path) -> Vec<String> {
        self.scripts.clear();
        let mut errors = Vec::new();
        let Some(scene) = self.runtime_scene.as_mut() else {
            return errors;
        };

        let entries: Vec<(Entity, String, Transform, ScriptComponent)> = scene
            .world
            .query::<ScriptComponent>()
            .into_iter()
            .filter(|(e, sc)| {
                sc.enabled
                    && scene
                        .world
                        .get_component::<Active>(*e)
                        .is_none_or(|a| a.0)
            })
            .map(|(e, sc)| {
                let name = scene
                    .world
                    .get_component::<Name>(e)
                    .map_or_else(|| format!("Entity {}", e.id()), |n| n.0.clone());
                let transform = scene
                    .world
                    .get_component::<Transform>(e)
                    .copied()
                    .unwrap_or(Transform::IDENTITY);
                (e, name, transform, sc.clone())
            })
            .collect();

        let empty_input = InputState::new();
        let host = ScriptHostView {
            input: &empty_input,
            elapsed_seconds: self.elapsed_seconds,
        };

        for (entity, name, transform, comp) in entries {
            let full_path = project_root.join(&comp.script_path);
            let source = match std::fs::read_to_string(&full_path) {
                Ok(s) => s,
                Err(err) => {
                    let msg = format!(
                        "[Script '{name}'] Failed to read '{}': {err}",
                        comp.script_path
                    );
                    error!("{msg}");
                    errors.push(msg);
                    continue;
                }
            };
            let overrides: HashMap<String, f32> = comp
                .float_overrides
                .iter()
                .map(|(k, &v)| (k.clone(), v))
                .collect();
            let mut instance = match ScriptInstance::from_source(&source, &overrides) {
                Ok(inst) => inst,
                Err(err) => {
                    let msg = format!("[Script '{}' on '{name}'] {err}", comp.script_path);
                    error!("{msg}");
                    errors.push(msg);
                    continue;
                }
            };

            let mut state = EntityScriptState::from_transform(&name, transform);
            match instance.call_on_start(&mut state, host) {
                Ok(rep) => {
                    if state.transform_dirty {
                        scene.world.insert_component(entity, state.to_transform());
                    }
                    for cmd in rep.commands {
                        match cmd {
                            ScriptCommand::Log(msg) => info!("[Script:{name}] {msg}"),
                            ScriptCommand::Warn(msg) => warn!("[Script:{name}] {msg}"),
                            _ => {}
                        }
                    }
                    self.scripts.insert(entity, instance);
                }
                Err(err) => {
                    let msg = format!("[Script '{}' on_start] {err}", comp.script_path);
                    error!("{msg}");
                    errors.push(msg);
                }
            }
        }

        if !self.scripts.is_empty() {
            scene.update_global_transforms();
            info!(
                active_scripts = self.scripts.len(),
                "Compiled and started ForgeScript behaviors"
            );
        }
        errors
    }

    /// Steps `on_update(dt)` for all compiled ForgeScript behaviors in the active runtime scene,
    /// applying transform mutations, physics impulses, and console logs, and returning any host
    /// commands (such as `PlaySound`) for the caller to dispatch.
    pub fn step_scripts(&mut self, dt: f32, input: &InputState) -> Vec<ScriptCommand> {
        let mut host_commands = Vec::new();
        if self.state != RuntimeState::Running || self.scripts.is_empty() {
            return host_commands;
        }
        let clamped_dt = dt.clamp(0.0, 0.1);
        let host = ScriptHostView {
            input,
            elapsed_seconds: self.elapsed_seconds,
        };

        let mut pending_jump: Option<f32> = None;
        let mut pending_bounce = false;
        let mut updated_transforms: Vec<(Entity, Transform)> = Vec::new();

        if let Some(scene) = self.runtime_scene.as_mut() {
            let entities: Vec<Entity> = self.scripts.keys().copied().collect();
            for entity in entities {
                if !scene.world.is_alive(entity) {
                    continue;
                }
                let is_active = scene
                    .world
                    .get_component::<Active>(entity)
                    .is_none_or(|a| a.0);
                if !is_active {
                    continue;
                }
                let name = scene
                    .world
                    .get_component::<Name>(entity)
                    .map_or_else(|| format!("Entity {}", entity.id()), |n| n.0.clone());
                let transform = scene
                    .world
                    .get_component::<Transform>(entity)
                    .copied()
                    .unwrap_or(Transform::IDENTITY);

                let mut state = EntityScriptState::from_transform(&name, transform);
                if let Some(inst) = self.scripts.get_mut(&entity) {
                    match inst.call_on_update(clamped_dt, &mut state, host) {
                        Ok(rep) => {
                            if state.transform_dirty {
                                let new_t = state.to_transform();
                                scene.world.insert_component(entity, new_t);
                                updated_transforms.push((entity, new_t));
                            }
                            for cmd in rep.commands {
                                match cmd {
                                    ScriptCommand::Log(msg) => info!("[Script:{name}] {msg}"),
                                    ScriptCommand::Warn(msg) => warn!("[Script:{name}] {msg}"),
                                    ScriptCommand::Jump2D(h) => pending_jump = Some(h),
                                    ScriptCommand::Bounce3D => pending_bounce = true,
                                    other => host_commands.push(other),
                                }
                            }
                        }
                        Err(err) => {
                            error!("[Script:{name}] {err}");
                        }
                    }
                }
            }
            if !updated_transforms.is_empty() {
                scene.update_global_transforms();
            }
        }

        for (entity, t) in updated_transforms {
            if self.slime_entity == Some(entity) {
                self.physics_2d
                    .set_position(entity, Vec2::new(t.translation.x, t.translation.y));
            }
            if self.ball_3d_entity == Some(entity) {
                self.physics_3d.set_position(entity, t.translation);
            }
        }
        if let Some(h) = pending_jump {
            let _ = self.trigger_2d_jump(h);
        }
        if pending_bounce {
            let _ = self.trigger_3d_bounce();
        }
        host_commands
    }

    /// Returns the number of compiled, running ForgeScript instances in Play Mode.
    #[must_use]
    pub fn active_script_count(&self) -> usize {
        self.scripts.len()
    }

    /// Fires a 2D jump impulse on the runtime Slime body, returning its world position.
    pub fn trigger_2d_jump(&mut self, horiz_hint: f32) -> Option<Vec2> {
        let slime = self.slime_entity?;
        let horiz = if horiz_hint.abs() > 0.1 {
            horiz_hint * 160.0
        } else {
            (self.elapsed_seconds * 2.0).sin() * 90.0
        };
        self.physics_2d
            .set_linear_velocity(slime, Vec2::new(horiz, 430.0));
        self.physics_2d.body_pose(slime).map(|(p, _)| p)
    }

    /// Fires an upward 3D bounce impulse on the runtime Physics Sphere body.
    pub fn trigger_3d_bounce(&mut self) -> bool {
        let Some(ball) = self.ball_3d_entity else {
            return false;
        };
        self.physics_3d.set_linear_velocity(
            ball,
            Vec3::new(
                (self.elapsed_seconds * 1.9).sin() * 1.2,
                6.2,
                (self.elapsed_seconds * 1.4).cos() * 1.2,
            ),
        );
        true
    }

    /// Syncs a manually moved entity's transform into the active runtime physics worlds.
    pub fn sync_physics_from_entity(&mut self, entity: Entity) {
        let Some(transform) = self
            .runtime_scene
            .as_ref()
            .and_then(|s| s.world.get_component::<Transform>(entity).copied())
        else {
            return;
        };
        if self.slime_entity == Some(entity) {
            self.physics_2d
                .set_position(entity, Vec2::new(transform.translation.x, transform.translation.y));
        }
        if self.ball_3d_entity == Some(entity) {
            self.physics_3d.set_position(entity, transform.translation);
        }
    }

    /// Returns the current world position of the runtime 2D Slime, if present.
    #[must_use]
    pub fn slime_position(&self) -> Option<Vec2> {
        self.slime_entity
            .and_then(|e| self.physics_2d.body_pose(e))
            .map(|(p, _)| p)
    }

    /// Returns the current [`RuntimeState`].
    #[must_use]
    pub const fn state(&self) -> RuntimeState {
        self.state
    }

    /// Returns `true` when the runtime session is active (`Running` or `Paused`).
    #[must_use]
    pub const fn is_active(&self) -> bool {
        !matches!(self.state, RuntimeState::Stopped)
    }

    /// Returns `true` when the runtime simulation is actively stepping (`Running`).
    #[must_use]
    pub const fn is_running(&self) -> bool {
        matches!(self.state, RuntimeState::Running)
    }

    /// Returns a shared reference to the isolated runtime [`Scene`] when active.
    #[must_use]
    pub fn scene(&self) -> Option<&Scene> {
        self.runtime_scene.as_ref()
    }

    /// Returns a mutable reference to the isolated runtime [`Scene`] when active.
    pub fn scene_mut(&mut self) -> Option<&mut Scene> {
        self.runtime_scene.as_mut()
    }

    /// Returns cumulative simulated runtime seconds.
    #[must_use]
    pub const fn elapsed_seconds(&self) -> f32 {
        self.elapsed_seconds
    }

    /// Returns total fixed 60 Hz ticks simulated in this runtime session.
    #[must_use]
    pub const fn total_fixed_ticks(&self) -> u64 {
        self.total_fixed_ticks
    }

    /// Returns the isolated 2D physics world.
    #[must_use]
    pub fn physics_2d(&self) -> &PhysicsWorld2D {
        &self.physics_2d
    }

    /// Returns the isolated 3D physics world.
    #[must_use]
    pub fn physics_3d(&self) -> &PhysicsWorld3D {
        &self.physics_3d
    }

    fn rebuild_physics_worlds(&mut self, tilemap_2d: &Tilemap2D) {
        // --- 2D Physics World ---
        self.physics_2d = PhysicsWorld2D::new(Vec2::new(0.0, -14.0), DEFAULT_PIXELS_PER_METER);
        for (idx, (center, half_extents)) in tilemap_2d
            .solid_tile_colliders()
            .into_iter()
            .enumerate()
        {
            let tile_entity = Entity::from_raw(100_000 + idx as u32, 0);
            self.physics_2d.add_entity_body(
                tile_entity,
                center,
                0.0,
                RigidBody2D::static_body(),
                Collider2D::cuboid(half_extents).with_restitution(0.35),
            );
        }

        // --- 3D Physics World ---
        self.physics_3d = PhysicsWorld3D::default();
        self.physics_3d.add_entity_body(
            Entity::from_raw(200_000, 0),
            Vec3::new(0.0, -0.5, 0.0),
            Quat::IDENTITY,
            RigidBody3D::static_body(),
            Collider3D::cuboid(Vec3::new(6.0, 0.5, 6.0)).with_restitution(0.5),
        );
        self.physics_3d.add_entity_body(
            Entity::from_raw(200_001, 0),
            Vec3::new(-2.3, 0.75, -0.6),
            Quat::IDENTITY,
            RigidBody3D::static_body(),
            Collider3D::cuboid(Vec3::new(0.55, 0.75, 0.55)),
        );
        self.physics_3d.add_entity_body(
            Entity::from_raw(200_002, 0),
            Vec3::new(2.3, 0.90, -0.5),
            Quat::IDENTITY,
            RigidBody3D::static_body(),
            Collider3D::capsule_y(0.425, 0.45),
        );

        let Some(scene) = self.runtime_scene.as_ref() else {
            return;
        };

        self.slime_entity = scene
            .world
            .query::<Tag>()
            .into_iter()
            .find(|(_, tag)| tag.as_str() == "PhysicsSlime2D")
            .map(|(e, _)| e);

        if let Some(slime) = self.slime_entity {
            let pos = scene
                .world
                .get_component::<Transform>(slime)
                .map_or(Vec2::new(-80.0, 140.0), |t| Vec2::new(t.translation.x, t.translation.y));
            let mut body = RigidBody2D::dynamic();
            body.lock_rotation = true;
            body.linear_damping = 0.25;
            self.physics_2d.add_entity_body(
                slime,
                pos,
                0.0,
                body,
                Collider2D::circle(24.0).with_restitution(0.55).with_friction(0.4),
            );
        }

        self.ball_3d_entity = scene
            .world
            .query::<Tag>()
            .into_iter()
            .find(|(_, tag)| tag.as_str() == "PhysicsBall3D")
            .map(|(e, _)| e);

        if let Some(ball) = self.ball_3d_entity {
            let pos = scene
                .world
                .get_component::<Transform>(ball)
                .map_or(Vec3::new(-1.35, 3.8, 1.85), |t| t.translation);
            self.physics_3d.add_entity_body(
                ball,
                pos,
                Quat::IDENTITY,
                RigidBody3D::dynamic(),
                Collider3D::sphere(0.65 * 0.72)
                    .with_restitution(0.72)
                    .with_friction(0.35),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use rustforge_scene::GameObjectKind;

    use super::*;

    #[test]
    fn play_pause_resume_and_stop_preserve_original_editor_scene() {
        let mut editor_scene = Scene::new("PlayIsolationTest", WorkspaceMode::Mode3D);
        let ball = editor_scene.create_object("Physics Ball", GameObjectKind::Sphere3D);
        editor_scene
            .world
            .insert_component(ball, Tag::new("PhysicsBall3D"));
        editor_scene
            .world
            .insert_component(ball, Transform::from_xyz(0.0, 5.0, 0.0));
        editor_scene.update_global_transforms();

        let original_doc = editor_scene.to_document();
        let tilemap = Tilemap2D::new("Empty", Vec2::splat(48.0));

        let mut runtime = GameRuntime::new();
        assert_eq!(runtime.state(), RuntimeState::Stopped);

        // Start Play Mode
        runtime
            .play(&editor_scene, Some("Physics Ball".to_owned()), &tilemap)
            .expect("start play");
        assert_eq!(runtime.state(), RuntimeState::Running);

        // Step 3D gravity physics for 0.5 seconds (ball should fall significantly)
        for _ in 0..30 {
            runtime.step(1.0 / 60.0, RuntimeInput::default(), WorkspaceMode::Mode3D);
        }
        let runtime_y_running = runtime
            .scene()
            .expect("runtime scene")
            .world
            .query::<Transform>()
            .first()
            .expect("ball transform")
            .1
            .translation
            .y;
        assert!(runtime_y_running < 4.5, "ball should fall under 3D gravity (y={runtime_y_running})");

        // Pause freezes simulation and preserves runtime state
        assert!(runtime.pause());
        assert_eq!(runtime.state(), RuntimeState::Paused);
        runtime.step(0.1, RuntimeInput::default(), WorkspaceMode::Mode3D);
        let runtime_y_paused = runtime
            .scene()
            .expect("runtime scene")
            .world
            .query::<Transform>()
            .first()
            .expect("ball transform")
            .1
            .translation
            .y;
        assert!((runtime_y_paused - runtime_y_running).abs() < 1e-5);

        // Resume continues simulation
        assert!(runtime.resume());
        assert_eq!(runtime.state(), RuntimeState::Running);
        runtime.step(0.05, RuntimeInput::default(), WorkspaceMode::Mode3D);

        // Mutate runtime scene destructively (delete entity during Play Mode!)
        let rt_ball = runtime.scene().unwrap().world.root_entities()[0];
        runtime.scene_mut().unwrap().delete_entity(rt_ball);
        assert_eq!(runtime.scene().unwrap().entity_count(), 0);

        // Stop releases runtime resources and restores untouched original editor scene!
        let (restored_doc, restored_sel) = runtime.stop().expect("restored snapshot");
        assert_eq!(runtime.state(), RuntimeState::Stopped);
        assert!(runtime.scene().is_none());
        assert_eq!(restored_doc, original_doc);
        assert_eq!(restored_sel.as_deref(), Some("Physics Ball"));
    }
}
