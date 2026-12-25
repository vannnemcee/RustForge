//! Parent-child entity hierarchy management, recursive despawn, and `GlobalTransform` propagation.

use rustforge_core::Transform;

use crate::components::{Children, GlobalTransform, Parent};
use crate::ecs::World;
use crate::entity::Entity;
use crate::error::{SceneError, SceneResult};

impl World {
    /// Attaches `child` beneath `parent`, detaching `child` from any previous parent.
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::EntityNotFound`] if either entity is not alive, or
    /// [`SceneError::CycleDetected`] if parenting would introduce a cycle.
    pub fn set_parent(&mut self, child: Entity, parent: Entity) -> SceneResult<()> {
        if !self.is_alive(child) {
            return Err(SceneError::EntityNotFound(child));
        }
        if !self.is_alive(parent) {
            return Err(SceneError::EntityNotFound(parent));
        }
        if child == parent {
            return Err(SceneError::CycleDetected { child, parent });
        }

        // Walk upward from `parent` to verify `child` is not already an ancestor.
        let mut cursor = self.parent_of(parent);
        while let Some(ancestor) = cursor {
            if ancestor == child {
                return Err(SceneError::CycleDetected { child, parent });
            }
            cursor = self.parent_of(ancestor);
        }

        // If already parented to the exact same parent, nothing to change.
        if self.parent_of(child) == Some(parent) {
            return Ok(());
        }

        // Detach from old parent if any.
        let _ = self.remove_parent(child);

        self.insert_component(child, Parent(parent));
        if let Some(children) = self.get_component_mut::<Children>(parent) {
            if !children.0.contains(&child) {
                children.0.push(child);
            }
        } else {
            self.insert_component(parent, Children(vec![child]));
        }

        Ok(())
    }

    /// Detaches `child` from its current parent (making it a root entity).
    ///
    /// Returns `true` if `child` had a parent and was detached.
    pub fn remove_parent(&mut self, child: Entity) -> bool {
        let Some(Parent(old_parent)) = self.remove_component::<Parent>(child) else {
            return false;
        };
        if let Some(children) = self.get_component_mut::<Children>(old_parent) {
            children.0.retain(|&c| c != child);
            if children.0.is_empty() {
                let _ = self.remove_component::<Children>(old_parent);
            }
        }
        true
    }

    /// Returns the direct parent of `entity`, if any and alive.
    #[must_use]
    pub fn parent_of(&self, entity: Entity) -> Option<Entity> {
        let parent = self.get_component::<Parent>(entity)?.0;
        self.is_alive(parent).then_some(parent)
    }

    /// Returns the ordered slice of direct children attached to `entity`.
    #[must_use]
    pub fn children_of(&self, entity: Entity) -> &[Entity] {
        self.get_component::<Children>(entity)
            .map_or(&[], Children::as_slice)
    }

    /// Returns all root entities (entities without a live parent), ordered by entity ID.
    #[must_use]
    pub fn root_entities(&self) -> Vec<Entity> {
        let mut roots: Vec<Entity> = self
            .entities()
            .filter(|&e| self.parent_of(e).is_none())
            .collect();
        roots.sort_by_key(|e| e.id());
        roots
    }

    /// Detaches `root` from its parent and despawns `root` together with all descendants.
    ///
    /// Returns the total number of entities despawned.
    pub fn despawn_recursive(&mut self, root: Entity) -> usize {
        if !self.is_alive(root) {
            return 0;
        }
        let _ = self.remove_parent(root);

        let mut stack = vec![root];
        let mut to_remove = Vec::new();
        while let Some(entity) = stack.pop() {
            to_remove.push(entity);
            for &child in self.children_of(entity) {
                if self.is_alive(child) {
                    stack.push(child);
                }
            }
        }

        let mut removed = 0;
        for entity in to_remove {
            if self.despawn(entity) {
                removed += 1;
            }
        }
        removed
    }

    /// Propagates local [`Transform`] components down the parent-child hierarchy to compute
    /// up-to-date [`GlobalTransform`] components for all live entities.
    pub fn propagate_transforms(&mut self) {
        let roots = self.root_entities();
        for root in roots {
            self.propagate_subtree(root, None);
        }
    }

    fn propagate_subtree(&mut self, entity: Entity, parent_global: Option<Transform>) {
        if !self.is_alive(entity) {
            return;
        }

        let local = self
            .get_component::<Transform>(entity)
            .copied()
            .unwrap_or(Transform::IDENTITY);

        let global = match parent_global {
            Some(parent) => parent.mul_transform(&local),
            None => local,
        };

        self.insert_component(entity, GlobalTransform(global));

        let children: Vec<Entity> = self.children_of(entity).to_vec();
        for child in children {
            self.propagate_subtree(child, Some(global));
        }
    }

    /// Returns the propagated [`GlobalTransform`] of `entity`, falling back to its local
    /// [`Transform`] if propagation has not yet been run.
    #[must_use]
    pub fn world_transform_of(&self, entity: Entity) -> Option<Transform> {
        self.get_component::<GlobalTransform>(entity)
            .map(|g| g.0)
            .or_else(|| self.get_component::<Transform>(entity).copied())
    }
}

#[cfg(test)]
mod tests {
    use rustforge_core::{Quat, Vec3};

    use super::*;

    #[test]
    fn propagates_transforms_across_three_hierarchy_levels() {
        let mut world = World::new();
        let grandparent = world.spawn();
        let parent = world.spawn();
        let child = world.spawn();

        // Grandparent at (10, 0, 0), rotated +90 deg around Y
        world.insert_component(
            grandparent,
            Transform::from_xyz(10.0, 0.0, 0.0)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
        );
        // Parent offset +2 along local X -> becomes (10, 0, -2) in world, scaled 2x
        world.insert_component(
            parent,
            Transform::from_xyz(2.0, 0.0, 0.0).with_scale(Vec3::splat(2.0)),
        );
        // Child offset +3 along local Y -> scaled by parent (6.0), world = (10, 6, -2)
        world.insert_component(child, Transform::from_xyz(0.0, 3.0, 0.0));

        world.set_parent(parent, grandparent).expect("parent link");
        world.set_parent(child, parent).expect("child link");
        world.propagate_transforms();

        let child_world = world.world_transform_of(child).expect("child global");
        assert!((child_world.translation - Vec3::new(10.0, 6.0, -2.0)).length() < 1e-4);
        assert_eq!(child_world.scale, Vec3::splat(2.0));
    }

    #[test]
    fn prevents_self_parenting_and_cycles() {
        let mut world = World::new();
        let a = world.spawn();
        let b = world.spawn();
        let c = world.spawn();

        assert!(matches!(
            world.set_parent(a, a),
            Err(SceneError::CycleDetected { .. })
        ));

        world.set_parent(b, a).expect("b under a");
        world.set_parent(c, b).expect("c under b");

        assert!(matches!(
            world.set_parent(a, c),
            Err(SceneError::CycleDetected { .. })
        ));
    }

    #[test]
    fn despawn_recursive_removes_entire_subtree_and_updates_parent() {
        let mut world = World::new();
        let root = world.spawn();
        let mid = world.spawn();
        let leaf = world.spawn();

        world.set_parent(mid, root).expect("mid under root");
        world.set_parent(leaf, mid).expect("leaf under mid");

        let removed = world.despawn_recursive(mid);
        assert_eq!(removed, 2);
        assert!(world.is_alive(root));
        assert!(!world.is_alive(mid));
        assert!(!world.is_alive(leaf));
        assert!(world.children_of(root).is_empty());
    }
}
