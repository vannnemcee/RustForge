//! Generational resource handles, typed resource pools, and singleton resource storage.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

/// Strongly-typed generational handle referencing an entry in a [`ResourcePool<T>`].
///
/// Reusing a freed slot increments its generation so stale handles safely fail lookups
/// instead of referencing newly inserted resources.
pub struct Handle<T> {
    index: u32,
    generation: u32,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Handle<T> {
    /// Constructs a handle from raw slot index and generation.
    #[must_use]
    pub const fn from_raw(index: u32, generation: u32) -> Self {
        Self {
            index,
            generation,
            _marker: PhantomData,
        }
    }

    /// Returns the slot index within the owning [`ResourcePool<T>`].
    #[must_use]
    pub const fn index(self) -> u32 {
        self.index
    }

    /// Returns the generation counter associated with this handle.
    #[must_use]
    pub const fn generation(self) -> u32 {
        self.generation
    }
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Handle<T> {}

impl<T> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && self.generation == other.generation
    }
}

impl<T> Eq for Handle<T> {}

impl<T> Hash for Handle<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.index.hash(state);
        self.generation.hash(state);
    }
}

impl<T> fmt::Debug for Handle<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Handle({}v{})", self.index, self.generation)
    }
}

#[derive(Debug)]
struct PoolSlot<T> {
    generation: u32,
    value: Option<T>,
}

/// Generational arena for storing engine resources (textures, meshes, materials, audio)
/// addressable via lightweight [`Handle<T>`] tokens.
#[derive(Debug)]
pub struct ResourcePool<T> {
    slots: Vec<PoolSlot<T>>,
    free_indices: Vec<u32>,
    len: usize,
}

impl<T> Default for ResourcePool<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> ResourcePool<T> {
    /// Creates an empty [`ResourcePool`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: Vec::new(),
            free_indices: Vec::new(),
            len: 0,
        }
    }

    /// Inserts `value` and returns its generational [`Handle<T>`].
    pub fn insert(&mut self, value: T) -> Handle<T> {
        self.len += 1;

        if let Some(index) = self.free_indices.pop() {
            let slot = &mut self.slots[index as usize];
            slot.value = Some(value);
            return Handle::from_raw(index, slot.generation);
        }

        let index = u32::try_from(self.slots.len()).expect("resource pool capacity exceeded u32");
        self.slots.push(PoolSlot {
            generation: 0,
            value: Some(value),
        });
        Handle::from_raw(index, 0)
    }

    /// Returns a shared reference to the resource if `handle` is still valid.
    #[must_use]
    pub fn get(&self, handle: Handle<T>) -> Option<&T> {
        let slot = self.slots.get(handle.index as usize)?;
        if slot.generation != handle.generation {
            return None;
        }
        slot.value.as_ref()
    }

    /// Returns a mutable reference to the resource if `handle` is still valid.
    #[must_use]
    pub fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut T> {
        let slot = self.slots.get_mut(handle.index as usize)?;
        if slot.generation != handle.generation {
            return None;
        }
        slot.value.as_mut()
    }

    /// Removes and returns the resource for `handle`, invalidating stale copies of `handle`.
    pub fn remove(&mut self, handle: Handle<T>) -> Option<T> {
        let slot = self.slots.get_mut(handle.index as usize)?;
        if slot.generation != handle.generation {
            return None;
        }
        let value = slot.value.take()?;
        slot.generation = slot.generation.wrapping_add(1);
        self.free_indices.push(handle.index);
        self.len -= 1;
        Some(value)
    }

    /// Returns `true` if `handle` currently points to a live resource.
    #[must_use]
    pub fn contains(&self, handle: Handle<T>) -> bool {
        self.get(handle).is_some()
    }

    /// Returns the number of live resources in the pool.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if there are no live resources in the pool.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Iterates over all live `(Handle<T>, &T)` pairs.
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &T)> {
        self.slots.iter().enumerate().filter_map(|(idx, slot)| {
            let value = slot.value.as_ref()?;
            let index = u32::try_from(idx).ok()?;
            Some((Handle::from_raw(index, slot.generation), value))
        })
    }

    /// Iterates mutably over all live `(Handle<T>, &mut T)` pairs.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Handle<T>, &mut T)> {
        self.slots.iter_mut().enumerate().filter_map(|(idx, slot)| {
            let value = slot.value.as_mut()?;
            let index = u32::try_from(idx).ok()?;
            Some((Handle::from_raw(index, slot.generation), value))
        })
    }
}

/// Type-erased singleton resource container keyed by [`TypeId`].
///
/// Stores global engine systems/state (such as `Time`, `InputState`, or asset caches)
/// with 100% safe downcasting.
#[derive(Default)]
pub struct Resources {
    entries: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
}

impl fmt::Debug for Resources {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Resources")
            .field("count", &self.entries.len())
            .finish()
    }
}

impl Resources {
    /// Creates an empty [`Resources`] container.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces the singleton resource of type `T`, returning any previous value.
    pub fn insert<T: Any + Send + Sync + 'static>(&mut self, resource: T) -> Option<T> {
        self.entries
            .insert(TypeId::of::<T>(), Box::new(resource))
            .and_then(|boxed| boxed.downcast::<T>().ok())
            .map(|boxed| *boxed)
    }

    /// Returns a shared reference to the singleton resource of type `T`, if present.
    #[must_use]
    pub fn get<T: Any + Send + Sync + 'static>(&self) -> Option<&T> {
        self.entries
            .get(&TypeId::of::<T>())
            .and_then(|boxed| boxed.downcast_ref::<T>())
    }

    /// Returns a mutable reference to the singleton resource of type `T`, if present.
    #[must_use]
    pub fn get_mut<T: Any + Send + Sync + 'static>(&mut self) -> Option<&mut T> {
        self.entries
            .get_mut(&TypeId::of::<T>())
            .and_then(|boxed| boxed.downcast_mut::<T>())
    }

    /// Removes and returns the singleton resource of type `T`, if present.
    pub fn remove<T: Any + Send + Sync + 'static>(&mut self) -> Option<T> {
        self.entries
            .remove(&TypeId::of::<T>())
            .and_then(|boxed| boxed.downcast::<T>().ok())
            .map(|boxed| *boxed)
    }

    /// Returns `true` if a resource of type `T` is currently stored.
    #[must_use]
    pub fn contains<T: Any + Send + Sync + 'static>(&self) -> bool {
        self.entries.contains_key(&TypeId::of::<T>())
    }

    /// Returns the number of registered singleton resources.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no singleton resources are stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_pool_reuses_slots_and_invalidates_stale_handles() {
        let mut pool = ResourcePool::new();
        let h1 = pool.insert("first".to_owned());
        assert_eq!(pool.get(h1).map(String::as_str), Some("first"));
        assert_eq!(pool.len(), 1);

        let removed = pool.remove(h1);
        assert_eq!(removed.as_deref(), Some("first"));
        assert!(pool.is_empty());
        assert!(!pool.contains(h1));

        let h2 = pool.insert("second".to_owned());
        assert_eq!(h2.index(), h1.index());
        assert_ne!(h2.generation(), h1.generation());
        assert_eq!(pool.get(h1), None);
        assert_eq!(pool.get(h2).map(String::as_str), Some("second"));
    }

    #[test]
    fn resources_insert_get_mut_and_remove() {
        #[derive(Debug, PartialEq, Eq)]
        struct Counter(u32);

        let mut resources = Resources::new();
        assert!(resources.is_empty());

        assert_eq!(resources.insert(Counter(1)), None);
        assert!(resources.contains::<Counter>());
        assert_eq!(resources.get::<Counter>(), Some(&Counter(1)));

        if let Some(counter) = resources.get_mut::<Counter>() {
            counter.0 += 4;
        }
        assert_eq!(resources.get::<Counter>(), Some(&Counter(5)));

        assert_eq!(resources.remove::<Counter>(), Some(Counter(5)));
        assert!(!resources.contains::<Counter>());
    }
}
