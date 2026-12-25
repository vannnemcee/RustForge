//! Core Entity Component System (`World`) and type-erased component storage.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;

use crate::entity::{Entity, EntityAllocator};

/// Marker trait automatically implemented for any `'static + Send + Sync` component type.
pub trait Component: Any + Send + Sync + 'static {}

impl<T: Any + Send + Sync + 'static> Component for T {}

trait AnyComponentStore: Send + Sync {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn remove_entity(&mut self, entity: Entity);
    fn clear(&mut self);
}

struct TypedComponentStore<T: Component> {
    data: HashMap<Entity, T>,
}

impl<T: Component> Default for TypedComponentStore<T> {
    fn default() -> Self {
        Self {
            data: HashMap::new(),
        }
    }
}

impl<T: Component> AnyComponentStore for TypedComponentStore<T> {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn remove_entity(&mut self, entity: Entity) {
        self.data.remove(&entity);
    }

    fn clear(&mut self) {
        self.data.clear();
    }
}

/// Owns all entities and their dynamically attached components.
///
/// Designed for 100% safe Rust (`unsafe_code = "deny"`), clean runtime cloning/isolation
/// in later milestones, and shared 2D/3D scene composition.
#[derive(Default)]
pub struct World {
    allocator: EntityAllocator,
    stores: HashMap<TypeId, Box<dyn AnyComponentStore>>,
}

impl fmt::Debug for World {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("World")
            .field("entity_count", &self.allocator.alive_count())
            .field("component_types", &self.stores.len())
            .finish()
    }
}

impl World {
    /// Creates a new empty ECS [`World`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Spawns a new empty [`Entity`].
    pub fn spawn(&mut self) -> Entity {
        self.allocator.allocate()
    }

    /// Despawns `entity` and removes all components attached to it.
    ///
    /// Returns `true` if `entity` was alive and removed.
    pub fn despawn(&mut self, entity: Entity) -> bool {
        if !self.allocator.deallocate(entity) {
            return false;
        }
        for store in self.stores.values_mut() {
            store.remove_entity(entity);
        }
        true
    }

    /// Returns `true` if `entity` is currently alive in this world.
    #[must_use]
    pub fn is_alive(&self, entity: Entity) -> bool {
        self.allocator.is_alive(entity)
    }

    /// Returns the number of live entities in this world.
    #[must_use]
    pub const fn entity_count(&self) -> usize {
        self.allocator.alive_count()
    }

    /// Returns the number of distinct component types currently registered in this world.
    #[must_use]
    pub fn component_type_count(&self) -> usize {
        self.stores.len()
    }

    /// Iterates over all live entities.
    pub fn entities(&self) -> impl Iterator<Item = Entity> + '_ {
        self.allocator.iter()
    }

    /// Attaches or replaces `component` on `entity`.
    ///
    /// Returns `false` if `entity` is dead/stale.
    pub fn insert_component<T: Component>(&mut self, entity: Entity, component: T) -> bool {
        if !self.allocator.is_alive(entity) {
            return false;
        }
        let store = self.store_mut_or_create::<T>();
        store.data.insert(entity, component);
        true
    }

    /// Removes and returns component `T` from `entity`, if present and alive.
    pub fn remove_component<T: Component>(&mut self, entity: Entity) -> Option<T> {
        if !self.allocator.is_alive(entity) {
            return None;
        }
        self.store_mut::<T>()?.data.remove(&entity)
    }

    /// Returns a shared reference to component `T` on `entity`, if present and alive.
    #[must_use]
    pub fn get_component<T: Component>(&self, entity: Entity) -> Option<&T> {
        if !self.allocator.is_alive(entity) {
            return None;
        }
        self.store::<T>()?.data.get(&entity)
    }

    /// Returns a mutable reference to component `T` on `entity`, if present and alive.
    #[must_use]
    pub fn get_component_mut<T: Component>(&mut self, entity: Entity) -> Option<&mut T> {
        if !self.allocator.is_alive(entity) {
            return None;
        }
        self.store_mut::<T>()?.data.get_mut(&entity)
    }

    /// Returns `true` if `entity` is alive and has component `T`.
    #[must_use]
    pub fn has_component<T: Component>(&self, entity: Entity) -> bool {
        self.get_component::<T>(entity).is_some()
    }

    /// Returns all `(Entity, &T)` pairs for entities carrying component `T`.
    #[must_use]
    pub fn query<T: Component>(&self) -> Vec<(Entity, &T)> {
        let Some(store) = self.store::<T>() else {
            return Vec::new();
        };
        store
            .data
            .iter()
            .map(|(&entity, component)| (entity, component))
            .collect()
    }

    /// Returns all `(Entity, &mut T)` pairs for entities carrying component `T`.
    #[must_use]
    pub fn query_mut<T: Component>(&mut self) -> Vec<(Entity, &mut T)> {
        let Some(store) = self.store_mut::<T>() else {
            return Vec::new();
        };
        store
            .data
            .iter_mut()
            .map(|(&entity, component)| (entity, component))
            .collect()
    }

    /// Returns all `(Entity, &A, &B)` tuples for entities carrying both `A` and `B`.
    #[must_use]
    pub fn query_two<A: Component, B: Component>(&self) -> Vec<(Entity, &A, &B)> {
        let (Some(store_a), Some(store_b)) = (self.store::<A>(), self.store::<B>()) else {
            return Vec::new();
        };

        store_a
            .data
            .iter()
            .filter_map(|(&entity, comp_a)| {
                let comp_b = store_b.data.get(&entity)?;
                Some((entity, comp_a, comp_b))
            })
            .collect()
    }

    /// Removes all entities and components from the world.
    pub fn clear(&mut self) {
        self.allocator.clear();
        for store in self.stores.values_mut() {
            store.clear();
        }
    }

    fn store<T: Component>(&self) -> Option<&TypedComponentStore<T>> {
        self.stores
            .get(&TypeId::of::<T>())
            .and_then(|s| s.as_any().downcast_ref::<TypedComponentStore<T>>())
    }

    fn store_mut<T: Component>(&mut self) -> Option<&mut TypedComponentStore<T>> {
        self.stores
            .get_mut(&TypeId::of::<T>())
            .and_then(|s| s.as_any_mut().downcast_mut::<TypedComponentStore<T>>())
    }

    fn store_mut_or_create<T: Component>(&mut self) -> &mut TypedComponentStore<T> {
        let entry = self
            .stores
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(TypedComponentStore::<T>::default()));

        entry
            .as_any_mut()
            .downcast_mut::<TypedComponentStore<T>>()
            .expect("component store TypeId invariant violated")
    }
}

#[cfg(test)]
mod tests {
    use rustforge_core::{Transform, Vec3};

    use crate::components::{Active, Name};

    use super::*;

    #[test]
    fn spawn_attach_query_and_despawn_entities() {
        let mut world = World::new();
        let e1 = world.spawn();
        let e2 = world.spawn();

        assert!(world.is_alive(e1));
        assert_eq!(world.entity_count(), 2);

        assert!(world.insert_component(e1, Name::new("Camera")));
        assert!(world.insert_component(e1, Transform::from_xyz(0.0, 2.0, 5.0)));
        assert!(world.insert_component(e2, Name::new("Sprite")));
        assert!(world.insert_component(e2, Active(true)));

        assert_eq!(
            world.get_component::<Name>(e1).map(Name::as_str),
            Some("Camera")
        );
        assert_eq!(world.query::<Name>().len(), 2);
        assert_eq!(world.query_two::<Name, Transform>().len(), 1);

        // Mutate via query_mut.
        for (_, transform) in world.query_mut::<Transform>() {
            transform.translation += Vec3::new(1.0, 0.0, 0.0);
        }
        assert_eq!(
            world.get_component::<Transform>(e1).map(|t| t.translation),
            Some(Vec3::new(1.0, 2.0, 5.0))
        );

        // Despawn cleans up all components and invalidates handle.
        assert!(world.despawn(e1));
        assert!(!world.is_alive(e1));
        assert_eq!(world.get_component::<Name>(e1), None);
        assert_eq!(world.query::<Transform>().len(), 0);
        assert_eq!(world.entity_count(), 1);

        // Respawn reuses slot with bumped generation; stale handle stays rejected.
        let e3 = world.spawn();
        assert_eq!(e3.id(), e1.id());
        assert_ne!(e3.generation(), e1.generation());
        assert!(!world.insert_component(e1, Name::new("Stale")));
        assert!(world.insert_component(e3, Name::new("Fresh")));
        assert_eq!(
            world.get_component::<Name>(e3).map(Name::as_str),
            Some("Fresh")
        );
    }
}
