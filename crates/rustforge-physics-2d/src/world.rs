//! Rapier2D physics world simulation, ECS transform synchronization, collision events,
//! and 2D raycasting.

use std::collections::HashMap;

use rapier2d::crossbeam::channel::{Receiver, Sender, unbounded};
use rapier2d::na::{Point2, Vector2};
use rapier2d::prelude::{
    ActiveEvents, CCDSolver, ChannelEventCollector, ColliderBuilder, ColliderHandle, ColliderSet,
    CollisionEvent, ContactForceEvent, DefaultBroadPhase, ImpulseJointSet, IntegrationParameters,
    IslandManager, MultibodyJointSet, NarrowPhase, PhysicsPipeline, QueryFilter, QueryPipeline,
    Ray, RigidBodyBuilder, RigidBodyHandle, RigidBodySet,
};
use rustforge_core::{Quat, Transform, Vec2, Vec3};
use rustforge_scene::{Entity, World};

use crate::types::{
    Collider2D, ColliderShape2D, CollisionEvent2D, RaycastHit2D, RigidBody2D, RigidBodyType2D,
};

/// 2D physics simulation world powered by **Rapier2D**.
///
/// Supports configurable `pixels_per_meter` scaling so pixel-space 2D scenes (e.g., `64 px/m`)
/// simulate with stable SI-meter numerics internally.
pub struct PhysicsWorld2D {
    gravity: Vec2,
    pixels_per_meter: f32,
    integration_parameters: IntegrationParameters,
    physics_pipeline: PhysicsPipeline,
    island_manager: IslandManager,
    broad_phase: DefaultBroadPhase,
    narrow_phase: NarrowPhase,
    rigid_body_set: RigidBodySet,
    collider_set: ColliderSet,
    impulse_joint_set: ImpulseJointSet,
    multibody_joint_set: MultibodyJointSet,
    ccd_solver: CCDSolver,
    query_pipeline: QueryPipeline,
    collision_send: Sender<CollisionEvent>,
    collision_recv: Receiver<CollisionEvent>,
    contact_force_send: Sender<ContactForceEvent>,
    contact_force_recv: Receiver<ContactForceEvent>,
    entity_to_body: HashMap<Entity, RigidBodyHandle>,
    collider_to_entity: HashMap<ColliderHandle, Entity>,
    events: Vec<CollisionEvent2D>,
}

impl Default for PhysicsWorld2D {
    fn default() -> Self {
        Self::new(Vec2::new(0.0, -9.81), 1.0)
    }
}

impl PhysicsWorld2D {
    /// Creates a new [`PhysicsWorld2D`] with the given `gravity` (in `m/s^2`) and
    /// `pixels_per_meter` conversion scale (`1.0` for meter units, e.g. `64.0` for pixel units).
    #[must_use]
    pub fn new(gravity: Vec2, pixels_per_meter: f32) -> Self {
        let (collision_send, collision_recv) = unbounded();
        let (contact_force_send, contact_force_recv) = unbounded();

        Self {
            gravity,
            pixels_per_meter: pixels_per_meter.max(0.01),
            integration_parameters: IntegrationParameters::default(),
            physics_pipeline: PhysicsPipeline::new(),
            island_manager: IslandManager::new(),
            broad_phase: DefaultBroadPhase::new(),
            narrow_phase: NarrowPhase::new(),
            rigid_body_set: RigidBodySet::new(),
            collider_set: ColliderSet::new(),
            impulse_joint_set: ImpulseJointSet::new(),
            multibody_joint_set: MultibodyJointSet::new(),
            ccd_solver: CCDSolver::new(),
            query_pipeline: QueryPipeline::new(),
            collision_send,
            collision_recv,
            contact_force_send,
            contact_force_recv,
            entity_to_body: HashMap::new(),
            collider_to_entity: HashMap::new(),
            events: Vec::new(),
        }
    }

    /// Returns the world gravity vector (`m/s^2`).
    #[must_use]
    pub const fn gravity(&self) -> Vec2 {
        self.gravity
    }

    /// Updates world gravity (`m/s^2`).
    pub fn set_gravity(&mut self, gravity: Vec2) {
        self.gravity = gravity;
    }

    /// Returns the `pixels_per_meter` conversion factor.
    #[must_use]
    pub const fn pixels_per_meter(&self) -> f32 {
        self.pixels_per_meter
    }

    /// Registers an ECS `entity` with a 2D rigid body and attached collider.
    ///
    /// Replaces any existing body previously registered for `entity`.
    pub fn add_entity_body(
        &mut self,
        entity: Entity,
        position: Vec2,
        rotation_radians: f32,
        body: RigidBody2D,
        collider: Collider2D,
    ) {
        self.remove_entity(entity);

        let inv_scale = 1.0 / self.pixels_per_meter;
        let rb_builder = match body.body_type {
            RigidBodyType2D::Static => RigidBodyBuilder::fixed(),
            RigidBodyType2D::Dynamic => RigidBodyBuilder::dynamic(),
            RigidBodyType2D::Kinematic => RigidBodyBuilder::kinematic_position_based(),
        };

        let mut rb = rb_builder
            .translation(Vector2::new(position.x * inv_scale, position.y * inv_scale))
            .rotation(rotation_radians)
            .gravity_scale(body.gravity_scale)
            .linear_damping(body.linear_damping)
            .linvel(Vector2::new(
                body.initial_velocity.x * inv_scale,
                body.initial_velocity.y * inv_scale,
            ));

        if body.lock_rotation {
            rb = rb.lock_rotations();
        }

        let body_handle = self.rigid_body_set.insert(rb.build());

        let col_builder = match collider.shape {
            ColliderShape2D::Box { half_extents } => ColliderBuilder::cuboid(
                (half_extents.x * inv_scale).max(0.001),
                (half_extents.y * inv_scale).max(0.001),
            ),
            ColliderShape2D::Circle { radius } => {
                ColliderBuilder::ball((radius * inv_scale).max(0.001))
            }
        };

        let col = col_builder
            .restitution(collider.restitution)
            .friction(collider.friction)
            .sensor(collider.is_sensor)
            .active_events(ActiveEvents::COLLISION_EVENTS)
            .build();

        let collider_handle =
            self.collider_set
                .insert_with_parent(col, body_handle, &mut self.rigid_body_set);

        self.entity_to_body.insert(entity, body_handle);
        self.collider_to_entity.insert(collider_handle, entity);
        self.query_pipeline.update(&self.collider_set);
    }

    /// Removes `entity`'s rigid body and attached colliders from the physics world.
    pub fn remove_entity(&mut self, entity: Entity) -> bool {
        let Some(body_handle) = self.entity_to_body.remove(&entity) else {
            return false;
        };
        if let Some(body) = self.rigid_body_set.get(body_handle) {
            for &ch in body.colliders() {
                self.collider_to_entity.remove(&ch);
            }
        }
        self.rigid_body_set.remove(
            body_handle,
            &mut self.island_manager,
            &mut self.collider_set,
            &mut self.impulse_joint_set,
            &mut self.multibody_joint_set,
            true,
        );
        self.query_pipeline.update(&self.collider_set);
        true
    }

    /// Applies an instantaneous linear impulse (in world units * mass / sec) to `entity`.
    pub fn apply_impulse(&mut self, entity: Entity, impulse: Vec2) {
        let inv_scale = 1.0 / self.pixels_per_meter;
        if let Some(&handle) = self.entity_to_body.get(&entity) {
            if let Some(rb) = self.rigid_body_set.get_mut(handle) {
                rb.apply_impulse(
                    Vector2::new(impulse.x * inv_scale, impulse.y * inv_scale),
                    true,
                );
            }
        }
    }

    /// Sets the linear velocity of `entity` in world units per second.
    pub fn set_linear_velocity(&mut self, entity: Entity, velocity: Vec2) {
        let inv_scale = 1.0 / self.pixels_per_meter;
        if let Some(&handle) = self.entity_to_body.get(&entity) {
            if let Some(rb) = self.rigid_body_set.get_mut(handle) {
                rb.set_linvel(
                    Vector2::new(velocity.x * inv_scale, velocity.y * inv_scale),
                    true,
                );
            }
        }
    }

    /// Teleports a rigid body to `position` (world units) and resets its linear velocity.
    pub fn set_position(&mut self, entity: Entity, position: Vec2) {
        let inv_scale = 1.0 / self.pixels_per_meter;
        if let Some(&handle) = self.entity_to_body.get(&entity) {
            if let Some(rb) = self.rigid_body_set.get_mut(handle) {
                rb.set_translation(
                    Vector2::new(position.x * inv_scale, position.y * inv_scale),
                    true,
                );
                rb.set_linvel(Vector2::new(0.0, 0.0), true);
            }
        }
    }

    /// Returns the current linear velocity of `entity` in world units per second.
    #[must_use]
    pub fn linear_velocity(&self, entity: Entity) -> Option<Vec2> {
        let handle = *self.entity_to_body.get(&entity)?;
        let rb = self.rigid_body_set.get(handle)?;
        let v = rb.linvel();
        Some(Vec2::new(
            v.x * self.pixels_per_meter,
            v.y * self.pixels_per_meter,
        ))
    }

    /// Returns the simulated `(position, rotation_radians)` of `entity` in world units.
    #[must_use]
    pub fn body_pose(&self, entity: Entity) -> Option<(Vec2, f32)> {
        let handle = *self.entity_to_body.get(&entity)?;
        let rb = self.rigid_body_set.get(handle)?;
        let pos = rb.translation();
        let angle = rb.rotation().angle();
        Some((
            Vec2::new(pos.x * self.pixels_per_meter, pos.y * self.pixels_per_meter),
            angle,
        ))
    }

    /// Steps the Rapier2D simulation forward by `dt` seconds and collects collision events.
    pub fn step(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        self.integration_parameters.dt = dt;
        let gravity = Vector2::new(self.gravity.x, self.gravity.y);
        let event_handler = ChannelEventCollector::new(
            self.collision_send.clone(),
            self.contact_force_send.clone(),
        );

        self.physics_pipeline.step(
            &gravity,
            &self.integration_parameters,
            &mut self.island_manager,
            &mut self.broad_phase,
            &mut self.narrow_phase,
            &mut self.rigid_body_set,
            &mut self.collider_set,
            &mut self.impulse_joint_set,
            &mut self.multibody_joint_set,
            &mut self.ccd_solver,
            Some(&mut self.query_pipeline),
            &(),
            &event_handler,
        );

        // Drain contact force channel (unused in M7) so it never grows unbounded.
        while self.contact_force_recv.try_recv().is_ok() {}

        self.events.clear();
        while let Ok(event) = self.collision_recv.try_recv() {
            match event {
                CollisionEvent::Started(c1, c2, _) => {
                    if let (Some(&entity_a), Some(&entity_b)) = (
                        self.collider_to_entity.get(&c1),
                        self.collider_to_entity.get(&c2),
                    ) {
                        self.events
                            .push(CollisionEvent2D::Started { entity_a, entity_b });
                    }
                }
                CollisionEvent::Stopped(c1, c2, _) => {
                    if let (Some(&entity_a), Some(&entity_b)) = (
                        self.collider_to_entity.get(&c1),
                        self.collider_to_entity.get(&c2),
                    ) {
                        self.events
                            .push(CollisionEvent2D::Stopped { entity_a, entity_b });
                    }
                }
            }
        }
    }

    /// Copies simulated 2D rigid body poses back into ECS [`Transform`] components.
    pub fn sync_to_world(&self, world: &mut World) {
        for (&entity, &handle) in &self.entity_to_body {
            let Some(rb) = self.rigid_body_set.get(handle) else {
                continue;
            };
            if !rb.is_dynamic() {
                continue;
            }
            if let Some(transform) = world.get_component_mut::<Transform>(entity) {
                let pos = rb.translation();
                transform.translation = Vec3::new(
                    pos.x * self.pixels_per_meter,
                    pos.y * self.pixels_per_meter,
                    transform.translation.z,
                );
                transform.rotation = Quat::from_rotation_z(rb.rotation().angle());
            }
        }
    }

    /// Returns collision events captured during the most recent [`Self::step`] call.
    #[must_use]
    pub fn collision_events(&self) -> &[CollisionEvent2D] {
        &self.events
    }

    /// Casts a 2D ray from `origin` along `direction` up to `max_distance` world units.
    #[must_use]
    pub fn raycast(&self, origin: Vec2, direction: Vec2, max_distance: f32) -> Option<RaycastHit2D> {
        let dir = direction.normalize_or_zero();
        if dir.length_squared() < 1e-6 || max_distance <= 0.0 {
            return None;
        }

        let inv_scale = 1.0 / self.pixels_per_meter;
        let ray = Ray::new(
            Point2::new(origin.x * inv_scale, origin.y * inv_scale),
            Vector2::new(dir.x, dir.y),
        );
        let (handle, intersection) = self.query_pipeline.cast_ray_and_get_normal(
            &self.rigid_body_set,
            &self.collider_set,
            &ray,
            max_distance * inv_scale,
            true,
            QueryFilter::default(),
        )?;

        let entity = *self.collider_to_entity.get(&handle)?;
        let hit_pt = ray.point_at(intersection.time_of_impact);
        Some(RaycastHit2D {
            entity,
            point: Vec2::new(
                hit_pt.x * self.pixels_per_meter,
                hit_pt.y * self.pixels_per_meter,
            ),
            normal: Vec2::new(intersection.normal.x, intersection.normal.y),
            distance: intersection.time_of_impact * self.pixels_per_meter,
        })
    }

    /// Returns the number of tracked 2D physics bodies.
    #[must_use]
    pub fn body_count(&self) -> usize {
        self.entity_to_body.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulates_gravity_collision_events_and_raycast() {
        let mut ecs = World::new();
        let floor = ecs.spawn();
        let ball = ecs.spawn();
        ecs.insert_component(floor, Transform::from_xy(0.0, -5.0));
        ecs.insert_component(ball, Transform::from_xy(0.0, 2.0));

        let mut physics = PhysicsWorld2D::new(Vec2::new(0.0, -9.81), 1.0);
        physics.add_entity_body(
            floor,
            Vec2::new(0.0, -5.0),
            0.0,
            RigidBody2D::static_body(),
            Collider2D::cuboid(Vec2::new(10.0, 0.5)),
        );
        physics.add_entity_body(
            ball,
            Vec2::new(0.0, 2.0),
            0.0,
            RigidBody2D::dynamic(),
            Collider2D::circle(0.5).with_restitution(0.3),
        );

        // Raycast downward from above ball should hit ball first.
        let hit = physics
            .raycast(Vec2::new(0.0, 5.0), Vec2::NEG_Y, 20.0)
            .expect("ray should hit ball");
        assert_eq!(hit.entity, ball);
        assert!((hit.distance - 2.5).abs() < 1e-2);

        // Step simulation until ball falls onto floor and generates a Started collision event.
        let mut saw_collision = false;
        for _ in 0..120 {
            physics.step(1.0 / 60.0);
            if physics.collision_events().iter().any(|ev| {
                matches!(
                    ev,
                    CollisionEvent2D::Started { entity_a, entity_b }
                        if (*entity_a == ball && *entity_b == floor)
                            || (*entity_a == floor && *entity_b == ball)
                )
            }) {
                saw_collision = true;
            }
        }
        assert!(saw_collision, "expected ball-floor collision event");

        physics.sync_to_world(&mut ecs);
        let ball_y = ecs
            .get_component::<Transform>(ball)
            .expect("ball transform")
            .translation
            .y;
        assert!(
            ball_y > -4.6 && ball_y < -2.0,
            "ball should rest/bounce above floor, got y={ball_y}"
        );
    }
}
