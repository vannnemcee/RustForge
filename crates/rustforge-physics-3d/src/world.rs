//! Rapier3D physics world simulation, ECS transform synchronization, collision events,
//! and 3D raycasting.

use std::collections::HashMap;

use rapier3d::crossbeam::channel::{Receiver, Sender, unbounded};
use rapier3d::na::{Point3, Quaternion, UnitQuaternion, Vector3};
use rapier3d::prelude::{
    ActiveEvents, CCDSolver, ChannelEventCollector, ColliderBuilder, ColliderHandle, ColliderSet,
    CollisionEvent, ContactForceEvent, DefaultBroadPhase, ImpulseJointSet, IntegrationParameters,
    IslandManager, MultibodyJointSet, NarrowPhase, PhysicsPipeline, QueryFilter, QueryPipeline,
    Ray, RigidBodyBuilder, RigidBodyHandle, RigidBodySet,
};
use rustforge_core::{Quat, Transform, Vec3};
use rustforge_scene::{Entity, World};

use crate::types::{
    Collider3D, ColliderShape3D, CollisionEvent3D, RaycastHit3D, RigidBody3D, RigidBodyType3D,
};

/// 3D physics simulation world powered by **Rapier3D**.
pub struct PhysicsWorld3D {
    gravity: Vec3,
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
    events: Vec<CollisionEvent3D>,
}

impl Default for PhysicsWorld3D {
    fn default() -> Self {
        Self::new(Vec3::new(0.0, -9.81, 0.0))
    }
}

impl PhysicsWorld3D {
    /// Creates a new [`PhysicsWorld3D`] with the given gravity vector (`m/s^2`).
    #[must_use]
    pub fn new(gravity: Vec3) -> Self {
        let (collision_send, collision_recv) = unbounded();
        let (contact_force_send, contact_force_recv) = unbounded();

        Self {
            gravity,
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

    /// Returns world gravity (`m/s^2`).
    #[must_use]
    pub const fn gravity(&self) -> Vec3 {
        self.gravity
    }

    /// Updates world gravity (`m/s^2`).
    pub fn set_gravity(&mut self, gravity: Vec3) {
        self.gravity = gravity;
    }

    /// Registers an ECS `entity` with a 3D rigid body and attached collider.
    pub fn add_entity_body(
        &mut self,
        entity: Entity,
        position: Vec3,
        rotation: Quat,
        body: RigidBody3D,
        collider: Collider3D,
    ) {
        self.remove_entity(entity);

        let rb_builder = match body.body_type {
            RigidBodyType3D::Static => RigidBodyBuilder::fixed(),
            RigidBodyType3D::Dynamic => RigidBodyBuilder::dynamic(),
            RigidBodyType3D::Kinematic => RigidBodyBuilder::kinematic_position_based(),
        };

        let unit_rot = UnitQuaternion::from_quaternion(Quaternion::new(
            rotation.w, rotation.x, rotation.y, rotation.z,
        ));
        let mut rb = rb_builder
            .translation(Vector3::new(position.x, position.y, position.z))
            .rotation(unit_rot.scaled_axis())
            .gravity_scale(body.gravity_scale)
            .linear_damping(body.linear_damping)
            .linvel(Vector3::new(
                body.initial_velocity.x,
                body.initial_velocity.y,
                body.initial_velocity.z,
            ));

        if body.lock_rotations {
            rb = rb.lock_rotations();
        }

        let body_handle = self.rigid_body_set.insert(rb.build());

        let col_builder = match collider.shape {
            ColliderShape3D::Box { half_extents } => ColliderBuilder::cuboid(
                half_extents.x.max(0.001),
                half_extents.y.max(0.001),
                half_extents.z.max(0.001),
            ),
            ColliderShape3D::Sphere { radius } => ColliderBuilder::ball(radius.max(0.001)),
            ColliderShape3D::Capsule {
                half_height,
                radius,
            } => ColliderBuilder::capsule_y(half_height.max(0.001), radius.max(0.001)),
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

    /// Removes `entity`'s rigid body and attached colliders.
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

    /// Applies a linear impulse to `entity`.
    pub fn apply_impulse(&mut self, entity: Entity, impulse: Vec3) {
        if let Some(&handle) = self.entity_to_body.get(&entity) {
            if let Some(rb) = self.rigid_body_set.get_mut(handle) {
                rb.apply_impulse(Vector3::new(impulse.x, impulse.y, impulse.z), true);
            }
        }
    }

    /// Sets linear velocity of `entity`.
    pub fn set_linear_velocity(&mut self, entity: Entity, velocity: Vec3) {
        if let Some(&handle) = self.entity_to_body.get(&entity) {
            if let Some(rb) = self.rigid_body_set.get_mut(handle) {
                rb.set_linvel(Vector3::new(velocity.x, velocity.y, velocity.z), true);
            }
        }
    }

    /// Teleports a rigid body to `position` and zeroes its velocities.
    pub fn set_position(&mut self, entity: Entity, position: Vec3) {
        if let Some(&handle) = self.entity_to_body.get(&entity) {
            if let Some(rb) = self.rigid_body_set.get_mut(handle) {
                rb.set_translation(Vector3::new(position.x, position.y, position.z), true);
                rb.set_linvel(Vector3::new(0.0, 0.0, 0.0), true);
                rb.set_angvel(Vector3::new(0.0, 0.0, 0.0), true);
            }
        }
    }

    /// Returns the simulated `(position, rotation)` of `entity`.
    #[must_use]
    pub fn body_pose(&self, entity: Entity) -> Option<(Vec3, Quat)> {
        let handle = *self.entity_to_body.get(&entity)?;
        let rb = self.rigid_body_set.get(handle)?;
        let pos = rb.translation();
        let rot = rb.rotation();
        Some((
            Vec3::new(pos.x, pos.y, pos.z),
            Quat::from_xyzw(rot.i, rot.j, rot.k, rot.w),
        ))
    }

    /// Steps the Rapier3D simulation forward by `dt` seconds and drains collision events.
    pub fn step(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        self.integration_parameters.dt = dt;
        let gravity = Vector3::new(self.gravity.x, self.gravity.y, self.gravity.z);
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
                            .push(CollisionEvent3D::Started { entity_a, entity_b });
                    }
                }
                CollisionEvent::Stopped(c1, c2, _) => {
                    if let (Some(&entity_a), Some(&entity_b)) = (
                        self.collider_to_entity.get(&c1),
                        self.collider_to_entity.get(&c2),
                    ) {
                        self.events
                            .push(CollisionEvent3D::Stopped { entity_a, entity_b });
                    }
                }
            }
        }
    }

    /// Copies simulated dynamic 3D rigid body poses back into ECS [`Transform`] components.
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
                let rot = rb.rotation();
                transform.translation = Vec3::new(pos.x, pos.y, pos.z);
                transform.rotation = Quat::from_xyzw(rot.i, rot.j, rot.k, rot.w);
            }
        }
    }

    /// Returns collision events captured during the most recent [`Self::step`].
    #[must_use]
    pub fn collision_events(&self) -> &[CollisionEvent3D] {
        &self.events
    }

    /// Casts a 3D ray from `origin` along `direction` up to `max_distance`.
    #[must_use]
    pub fn raycast(&self, origin: Vec3, direction: Vec3, max_distance: f32) -> Option<RaycastHit3D> {
        let dir = direction.normalize_or_zero();
        if dir.length_squared() < 1e-6 || max_distance <= 0.0 {
            return None;
        }
        let ray = Ray::new(
            Point3::new(origin.x, origin.y, origin.z),
            Vector3::new(dir.x, dir.y, dir.z),
        );
        let (handle, intersection) = self.query_pipeline.cast_ray_and_get_normal(
            &self.rigid_body_set,
            &self.collider_set,
            &ray,
            max_distance,
            true,
            QueryFilter::default(),
        )?;

        let entity = *self.collider_to_entity.get(&handle)?;
        let pt = ray.point_at(intersection.time_of_impact);
        Some(RaycastHit3D {
            entity,
            point: Vec3::new(pt.x, pt.y, pt.z),
            normal: Vec3::new(
                intersection.normal.x,
                intersection.normal.y,
                intersection.normal.z,
            ),
            distance: intersection.time_of_impact,
        })
    }

    /// Returns the number of tracked 3D physics bodies.
    #[must_use]
    pub fn body_count(&self) -> usize {
        self.entity_to_body.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulates_3d_gravity_capsule_collision_and_raycast() {
        let mut ecs = World::new();
        let floor = ecs.spawn();
        let sphere = ecs.spawn();
        let capsule = ecs.spawn();
        ecs.insert_component(floor, Transform::from_xyz(0.0, -0.5, 0.0));
        ecs.insert_component(sphere, Transform::from_xyz(0.0, 3.0, 0.0));
        ecs.insert_component(capsule, Transform::from_xyz(4.0, 1.0, 0.0));

        let mut physics = PhysicsWorld3D::default();
        physics.add_entity_body(
            floor,
            Vec3::new(0.0, -0.5, 0.0),
            Quat::IDENTITY,
            RigidBody3D::static_body(),
            Collider3D::cuboid(Vec3::new(10.0, 0.5, 10.0)),
        );
        physics.add_entity_body(
            sphere,
            Vec3::new(0.0, 3.0, 0.0),
            Quat::IDENTITY,
            RigidBody3D::dynamic(),
            Collider3D::sphere(0.5).with_restitution(0.4),
        );
        physics.add_entity_body(
            capsule,
            Vec3::new(4.0, 1.0, 0.0),
            Quat::IDENTITY,
            RigidBody3D::static_body(),
            Collider3D::capsule_y(0.5, 0.4),
        );

        let hit = physics
            .raycast(Vec3::new(0.0, 6.0, 0.0), Vec3::NEG_Y, 20.0)
            .expect("ray should hit sphere");
        assert_eq!(hit.entity, sphere);
        assert!((hit.distance - 2.5).abs() < 1e-2);

        let mut saw_collision = false;
        for _ in 0..120 {
            physics.step(1.0 / 60.0);
            if physics.collision_events().iter().any(|ev| {
                matches!(
                    ev,
                    CollisionEvent3D::Started { entity_a, entity_b }
                        if (*entity_a == sphere && *entity_b == floor)
                            || (*entity_a == floor && *entity_b == sphere)
                )
            }) {
                saw_collision = true;
            }
        }
        assert!(saw_collision, "expected 3D sphere-floor collision event");

        physics.sync_to_world(&mut ecs);
        let y = ecs
            .get_component::<Transform>(sphere)
            .expect("sphere transform")
            .translation
            .y;
        assert!(y >= 0.4 && y < 2.2, "sphere should rest/bounce above floor, got y={y}");
    }
}
