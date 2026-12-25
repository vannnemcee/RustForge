//! Named input action bindings for decoupled gameplay and editor controls.

use std::collections::HashMap;

use crate::key::{KeyCode, MouseButton};
use crate::state::InputState;

/// A single hardware trigger bound to a named action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputBinding {
    /// Triggered by a keyboard key.
    Key(KeyCode),
    /// Triggered by a mouse button.
    Mouse(MouseButton),
}

/// Maps logical action names (e.g. `"jump"`, `"move_left"`, `"toggle_workspace"`)
/// to one or more [`InputBinding`] triggers.
#[derive(Debug, Clone, Default)]
pub struct ActionMap {
    bindings: HashMap<String, Vec<InputBinding>>,
}

impl ActionMap {
    /// Creates an empty [`ActionMap`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds a trigger to `action`, avoiding duplicate bindings.
    pub fn bind(&mut self, action: impl Into<String>, binding: InputBinding) {
        let entry = self.bindings.entry(action.into()).or_default();
        if !entry.contains(&binding) {
            entry.push(binding);
        }
    }

    /// Removes all bindings for `action`.
    pub fn unbind_action(&mut self, action: &str) {
        self.bindings.remove(action);
    }

    /// Returns `true` if any trigger bound to `action` is currently held down.
    #[must_use]
    pub fn is_action_down(&self, action: &str, input: &InputState) -> bool {
        self.bindings.get(action).is_some_and(|list| {
            list.iter().any(|binding| match *binding {
                InputBinding::Key(k) => input.is_key_down(k),
                InputBinding::Mouse(b) => input.is_mouse_down(b),
            })
        })
    }

    /// Returns `true` if any trigger bound to `action` was pressed this frame.
    #[must_use]
    pub fn is_action_just_pressed(&self, action: &str, input: &InputState) -> bool {
        self.bindings.get(action).is_some_and(|list| {
            list.iter().any(|binding| match *binding {
                InputBinding::Key(k) => input.is_key_just_pressed(k),
                InputBinding::Mouse(b) => input.is_mouse_just_pressed(b),
            })
        })
    }

    /// Returns `true` if any trigger bound to `action` was released this frame.
    #[must_use]
    pub fn is_action_just_released(&self, action: &str, input: &InputState) -> bool {
        self.bindings.get(action).is_some_and(|list| {
            list.iter().any(|binding| match *binding {
                InputBinding::Key(k) => input.is_key_just_released(k),
                InputBinding::Mouse(b) => input.is_mouse_just_released(b),
            })
        })
    }

    /// Computes a signed `-1.0..=1.0` axis value from two opposing logical actions.
    #[must_use]
    pub fn axis(&self, negative_action: &str, positive_action: &str, input: &InputState) -> f32 {
        let neg = if self.is_action_down(negative_action, input) {
            1.0
        } else {
            0.0
        };
        let pos = if self.is_action_down(positive_action, input) {
            1.0
        } else {
            0.0
        };
        pos - neg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_multiple_bindings_for_same_action() {
        let mut actions = ActionMap::new();
        actions.bind("jump", InputBinding::Key(KeyCode::Space));
        actions.bind("jump", InputBinding::Key(KeyCode::W));
        actions.bind("fire", InputBinding::Mouse(MouseButton::Left));

        let mut input = InputState::new();
        input.on_key_pressed(KeyCode::W);
        assert!(actions.is_action_just_pressed("jump", &input));
        assert!(actions.is_action_down("jump", &input));
        assert!(!actions.is_action_down("fire", &input));

        input.on_mouse_button_pressed(MouseButton::Left);
        assert!(actions.is_action_just_pressed("fire", &input));
    }
}
