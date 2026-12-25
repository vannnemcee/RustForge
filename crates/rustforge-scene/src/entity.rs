//! Generational entity identifiers and slot allocator for the RustForge ECS.

use std::fmt;

/// Lightweight generational identifier for an entity inside a [`crate::World`].
///
/// Reusing a despawned entity index increments its generation so stale `Entity` handles
/// never accidentally refer to newly spawned entities.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Entity {
    id: u32,
    generation: u32,
}

impl Entity {
    /// Creates an [`Entity`] from raw slot index and generation.
    #[must_use]
    pub const fn from_raw(id: u32, generation: u32) -> Self {
        Self { id, generation }
    }

    /// Returns the numeric slot index of this entity.
    #[must_use]
    pub const fn id(self) -> u32 {
        self.id
    }

    /// Returns the generation counter of this entity.
    #[must_use]
    pub const fn generation(self) -> u32 {
        self.generation
    }
}

impl fmt::Debug for Entity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Entity({}v{})", self.id, self.generation)
    }
}

impl fmt::Display for Entity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Entity({}v{})", self.id, self.generation)
    }
}

#[derive(Debug, Clone)]
struct EntitySlot {
    generation: u32,
    alive: bool,
}

/// Allocates and recycles generational [`Entity`] identifiers.
#[derive(Debug, Default)]
pub struct EntityAllocator {
    slots: Vec<EntitySlot>,
    free_ids: Vec<u32>,
    alive_count: usize,
}

impl EntityAllocator {
    /// Creates a new empty [`EntityAllocator`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: Vec::new(),
            free_ids: Vec::new(),
            alive_count: 0,
        }
    }

    /// Allocates a new live [`Entity`].
    pub fn allocate(&mut self) -> Entity {
        self.alive_count += 1;

        if let Some(id) = self.free_ids.pop() {
            let slot = &mut self.slots[id as usize];
            slot.alive = true;
            return Entity::from_raw(id, slot.generation);
        }

        let id = u32::try_from(self.slots.len()).expect("entity capacity exceeded u32");
        self.slots.push(EntitySlot {
            generation: 0,
            alive: true,
        });
        Entity::from_raw(id, 0)
    }

    /// Deallocates `entity`, incrementing its generation counter.
    ///
    /// Returns `true` if `entity` was alive and removed, or `false` if already stale/dead.
    pub fn deallocate(&mut self, entity: Entity) -> bool {
        let Some(slot) = self.slots.get_mut(entity.id as usize) else {
            return false;
        };
        if !slot.alive || slot.generation != entity.generation {
            return false;
        }
        slot.alive = false;
        slot.generation = slot.generation.wrapping_add(1);
        self.free_ids.push(entity.id);
        self.alive_count -= 1;
        true
    }

    /// Returns `true` if `entity` is currently alive and matches the active generation.
    #[must_use]
    pub fn is_alive(&self, entity: Entity) -> bool {
        self.slots
            .get(entity.id as usize)
            .is_some_and(|slot| slot.alive && slot.generation == entity.generation)
    }

    /// Returns the number of currently alive entities.
    #[must_use]
    pub const fn alive_count(&self) -> usize {
        self.alive_count
    }

    /// Iterates over all currently alive [`Entity`] handles.
    pub fn iter(&self) -> impl Iterator<Item = Entity> + '_ {
        self.slots.iter().enumerate().filter_map(|(idx, slot)| {
            if !slot.alive {
                return None;
            }
            let id = u32::try_from(idx).ok()?;
            Some(Entity::from_raw(id, slot.generation))
        })
    }

    /// Clears all entities and resets the allocator.
    pub fn clear(&mut self) {
        self.slots.clear();
        self.free_ids.clear();
        self.alive_count = 0;
    }
}
