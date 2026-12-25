//! Per-frame keyboard and mouse input state tracking.

use std::collections::HashSet;

use rustforge_core::Vec2;

use crate::key::{KeyCode, MouseButton};

/// Tracks pressed, just-pressed, and just-released keyboard/mouse states alongside
/// cursor position, frame mouse delta, and scroll wheel delta.
#[derive(Debug, Clone, Default)]
pub struct InputState {
    keys_down: HashSet<KeyCode>,
    keys_just_pressed: HashSet<KeyCode>,
    keys_just_released: HashSet<KeyCode>,

    mouse_down: HashSet<MouseButton>,
    mouse_just_pressed: HashSet<MouseButton>,
    mouse_just_released: HashSet<MouseButton>,

    mouse_position: Vec2,
    mouse_delta: Vec2,
    scroll_delta: Vec2,
    has_cursor_position: bool,
}

impl InputState {
    /// Creates an empty [`InputState`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears single-frame edge states (`just_pressed`, `just_released`, `mouse_delta`,
    /// `scroll_delta`). Call once per frame after processing game/editor input.
    pub fn begin_frame(&mut self) {
        self.keys_just_pressed.clear();
        self.keys_just_released.clear();
        self.mouse_just_pressed.clear();
        self.mouse_just_released.clear();
        self.mouse_delta = Vec2::ZERO;
        self.scroll_delta = Vec2::ZERO;
    }

    /// Clears all held and edge states (for example, when the application window loses focus).
    pub fn clear_all(&mut self) {
        self.keys_down.clear();
        self.keys_just_pressed.clear();
        self.keys_just_released.clear();
        self.mouse_down.clear();
        self.mouse_just_pressed.clear();
        self.mouse_just_released.clear();
        self.mouse_delta = Vec2::ZERO;
        self.scroll_delta = Vec2::ZERO;
        self.has_cursor_position = false;
    }

    /// Records a key press event (ignoring auto-repeat for `just_pressed`).
    pub fn on_key_pressed(&mut self, key: KeyCode) {
        if self.keys_down.insert(key) {
            self.keys_just_pressed.insert(key);
        }
    }

    /// Records a key release event.
    pub fn on_key_released(&mut self, key: KeyCode) {
        if self.keys_down.remove(&key) {
            self.keys_just_released.insert(key);
        }
    }

    /// Records a mouse button press event.
    pub fn on_mouse_button_pressed(&mut self, button: MouseButton) {
        if self.mouse_down.insert(button) {
            self.mouse_just_pressed.insert(button);
        }
    }

    /// Records a mouse button release event.
    pub fn on_mouse_button_released(&mut self, button: MouseButton) {
        if self.mouse_down.remove(&button) {
            self.mouse_just_released.insert(button);
        }
    }

    /// Records a new cursor position in window pixel coordinates and accumulates frame delta.
    pub fn on_mouse_moved(&mut self, position: Vec2) {
        if self.has_cursor_position {
            self.mouse_delta += position - self.mouse_position;
        } else {
            self.has_cursor_position = true;
        }
        self.mouse_position = position;
    }

    /// Accumulates mouse wheel scroll delta for the current frame.
    pub fn on_mouse_wheel(&mut self, delta: Vec2) {
        self.scroll_delta += delta;
    }

    /// Returns `true` while `key` is held down.
    #[must_use]
    pub fn is_key_down(&self, key: KeyCode) -> bool {
        self.keys_down.contains(&key)
    }

    /// Returns `true` only on the frame `key` transitioned from up to down.
    #[must_use]
    pub fn is_key_just_pressed(&self, key: KeyCode) -> bool {
        self.keys_just_pressed.contains(&key)
    }

    /// Returns `true` only on the frame `key` transitioned from down to up.
    #[must_use]
    pub fn is_key_just_released(&self, key: KeyCode) -> bool {
        self.keys_just_released.contains(&key)
    }

    /// Returns `true` while `button` is held down.
    #[must_use]
    pub fn is_mouse_down(&self, button: MouseButton) -> bool {
        self.mouse_down.contains(&button)
    }

    /// Returns `true` only on the frame `button` transitioned from up to down.
    #[must_use]
    pub fn is_mouse_just_pressed(&self, button: MouseButton) -> bool {
        self.mouse_just_pressed.contains(&button)
    }

    /// Returns `true` only on the frame `button` transitioned from down to up.
    #[must_use]
    pub fn is_mouse_just_released(&self, button: MouseButton) -> bool {
        self.mouse_just_released.contains(&button)
    }

    /// Returns the latest cursor position in window coordinates.
    #[must_use]
    pub const fn mouse_position(&self) -> Vec2 {
        self.mouse_position
    }

    /// Returns accumulated cursor motion during the current frame.
    #[must_use]
    pub const fn mouse_delta(&self) -> Vec2 {
        self.mouse_delta
    }

    /// Returns accumulated scroll wheel delta during the current frame.
    #[must_use]
    pub const fn scroll_delta(&self) -> Vec2 {
        self.scroll_delta
    }

    /// Returns `-1.0`, `0.0`, or `1.0` from a pair of opposing keys.
    #[must_use]
    pub fn key_axis(&self, negative: KeyCode, positive: KeyCode) -> f32 {
        let neg = if self.is_key_down(negative) { 1.0 } else { 0.0 };
        let pos = if self.is_key_down(positive) { 1.0 } else { 0.0 };
        pos - neg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_key_press_hold_and_release_across_frames() {
        let mut input = InputState::new();
        input.on_key_pressed(KeyCode::W);
        assert!(input.is_key_down(KeyCode::W));
        assert!(input.is_key_just_pressed(KeyCode::W));
        assert!(!input.is_key_just_released(KeyCode::W));

        // Next frame: still held, no longer just_pressed.
        input.begin_frame();
        assert!(input.is_key_down(KeyCode::W));
        assert!(!input.is_key_just_pressed(KeyCode::W));

        // Repeat press while already down does not re-trigger just_pressed.
        input.on_key_pressed(KeyCode::W);
        assert!(!input.is_key_just_pressed(KeyCode::W));

        // Release.
        input.on_key_released(KeyCode::W);
        assert!(!input.is_key_down(KeyCode::W));
        assert!(input.is_key_just_released(KeyCode::W));

        input.begin_frame();
        assert!(!input.is_key_just_released(KeyCode::W));
    }

    #[test]
    fn tracks_mouse_position_delta_and_scroll() {
        let mut input = InputState::new();
        input.on_mouse_moved(Vec2::new(100.0, 200.0));
        assert_eq!(input.mouse_position(), Vec2::new(100.0, 200.0));
        assert_eq!(input.mouse_delta(), Vec2::ZERO);

        input.on_mouse_moved(Vec2::new(115.0, 190.0));
        assert_eq!(input.mouse_delta(), Vec2::new(15.0, -10.0));

        input.on_mouse_wheel(Vec2::new(0.0, 2.0));
        assert_eq!(input.scroll_delta(), Vec2::new(0.0, 2.0));

        input.begin_frame();
        assert_eq!(input.mouse_delta(), Vec2::ZERO);
        assert_eq!(input.scroll_delta(), Vec2::ZERO);
    }

    #[test]
    fn key_axis_computes_signed_direction() {
        let mut input = InputState::new();
        assert_eq!(input.key_axis(KeyCode::A, KeyCode::D), 0.0);

        input.on_key_pressed(KeyCode::D);
        assert_eq!(input.key_axis(KeyCode::A, KeyCode::D), 1.0);

        input.on_key_pressed(KeyCode::A);
        assert_eq!(input.key_axis(KeyCode::A, KeyCode::D), 0.0);

        input.on_key_released(KeyCode::D);
        assert_eq!(input.key_axis(KeyCode::A, KeyCode::D), -1.0);
    }
}
