//! Undo / Redo scene history stack powered by versioned [`SceneDocument`] snapshots.

use rustforge_scene::{Scene, SceneDocument};

/// A recorded point-in-time snapshot of the editable [`Scene`] and selection state.
#[derive(Debug, Clone, PartialEq)]
pub struct HistorySnapshot {
    /// Human-readable description of the action (e.g., `"Move Entity"`, `"Create Cube3D"`).
    pub label: String,
    /// Serialized scene document preserving entities, hierarchy, and components.
    pub document: SceneDocument,
    /// Optional name of the entity selected when this snapshot was captured.
    pub selected_name: Option<String>,
}

/// Bounded Undo / Redo command history stack for the RustForge editor.
#[derive(Debug, Clone)]
pub struct UndoHistory {
    undo_stack: Vec<HistorySnapshot>,
    redo_stack: Vec<HistorySnapshot>,
    max_entries: usize,
}

impl Default for UndoHistory {
    fn default() -> Self {
        Self::new(64)
    }
}

impl UndoHistory {
    /// Creates an empty [`UndoHistory`] capped to `max_entries` undo steps (minimum `1`).
    #[must_use]
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    /// Captures the current scene state *before* an edit is applied and clears the redo stack.
    pub fn record_before_change(
        &mut self,
        label: impl Into<String>,
        scene: &Scene,
        selected_name: Option<String>,
    ) {
        let snapshot = HistorySnapshot {
            label: label.into(),
            document: scene.to_document(),
            selected_name,
        };
        if self.undo_stack.len() >= self.max_entries {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snapshot);
        self.redo_stack.clear();
    }

    /// Pops the latest undo snapshot and pushes the current scene onto the redo stack.
    pub fn undo(
        &mut self,
        current_scene: &Scene,
        current_selected: Option<String>,
    ) -> Option<HistorySnapshot> {
        let target = self.undo_stack.pop()?;
        self.redo_stack.push(HistorySnapshot {
            label: target.label.clone(),
            document: current_scene.to_document(),
            selected_name: current_selected,
        });
        Some(target)
    }

    /// Pops the latest redo snapshot and pushes the current scene onto the undo stack.
    pub fn redo(
        &mut self,
        current_scene: &Scene,
        current_selected: Option<String>,
    ) -> Option<HistorySnapshot> {
        let target = self.redo_stack.pop()?;
        self.undo_stack.push(HistorySnapshot {
            label: target.label.clone(),
            document: current_scene.to_document(),
            selected_name: current_selected,
        });
        Some(target)
    }

    /// Returns `true` if at least one undo step is available.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    /// Returns `true` if at least one redo step is available.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Number of stored undo snapshots.
    #[must_use]
    pub fn undo_count(&self) -> usize {
        self.undo_stack.len()
    }

    /// Number of stored redo snapshots.
    #[must_use]
    pub fn redo_count(&self) -> usize {
        self.redo_stack.len()
    }

    /// Label of the next action that will be undone, if any.
    #[must_use]
    pub fn next_undo_label(&self) -> Option<&str> {
        self.undo_stack.last().map(|s| s.label.as_str())
    }

    /// Label of the next action that will be redone, if any.
    #[must_use]
    pub fn next_redo_label(&self) -> Option<&str> {
        self.redo_stack.last().map(|s| s.label.as_str())
    }

    /// Clears both undo and redo stacks.
    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}

#[cfg(test)]
mod tests {
    use rustforge_core::WorkspaceMode;
    use rustforge_scene::GameObjectKind;

    use super::*;

    #[test]
    fn undo_and_redo_restore_scene_snapshots_and_clear_redo_on_new_edit() {
        let mut history = UndoHistory::new(4);
        let mut scene = Scene::new("Test", WorkspaceMode::Mode3D);
        let cube = scene.create_object("Cube", GameObjectKind::Cube3D);

        assert!(!history.can_undo());
        assert!(!history.can_redo());

        history.record_before_change("Add Sphere", &scene, Some("Cube".to_owned()));
        let _sphere = scene.create_object("Sphere", GameObjectKind::Sphere3D);
        assert_eq!(scene.entity_count(), 2);
        assert_eq!(history.next_undo_label(), Some("Add Sphere"));

        let undone = history
            .undo(&scene, Some("Sphere".to_owned()))
            .expect("undo snapshot");
        scene = Scene::from_document(&undone.document).expect("restore");
        assert_eq!(scene.entity_count(), 1);
        assert!(history.can_redo());

        let redone = history
            .redo(&scene, Some("Cube".to_owned()))
            .expect("redo snapshot");
        scene = Scene::from_document(&redone.document).expect("restore redo");
        assert_eq!(scene.entity_count(), 2);
        assert!(!history.can_redo());

        // New edit invalidates redo stack
        let _ = history.undo(&scene, None);
        assert!(history.can_redo());
        let _ = cube;
        history.record_before_change("Another Edit", &scene, None);
        assert!(!history.can_redo());
    }

    #[test]
    fn evicts_oldest_snapshots_when_capacity_exceeded() {
        let mut history = UndoHistory::new(2);
        let scene = Scene::new("Cap", WorkspaceMode::Mode2D);
        history.record_before_change("Step 1", &scene, None);
        history.record_before_change("Step 2", &scene, None);
        history.record_before_change("Step 3", &scene, None);

        assert_eq!(history.undo_count(), 2);
        assert_eq!(history.next_undo_label(), Some("Step 3"));
    }
}
