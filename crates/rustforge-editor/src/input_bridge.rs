//! Translates `winit` window input events into engine-native `rustforge-input` types.

use rustforge_core::Vec2;
use rustforge_input::{InputState, KeyCode, MouseButton};
use winit::event::{ElementState, KeyEvent, MouseScrollDelta, WindowEvent};
use winit::keyboard::PhysicalKey;

/// Maps a `winit` physical key code into a RustForge [`KeyCode`].
#[must_use]
pub const fn map_key_code(key: winit::keyboard::KeyCode) -> Option<KeyCode> {
    use winit::keyboard::KeyCode as W;
    match key {
        W::KeyA => Some(KeyCode::A),
        W::KeyB => Some(KeyCode::B),
        W::KeyC => Some(KeyCode::C),
        W::KeyD => Some(KeyCode::D),
        W::KeyE => Some(KeyCode::E),
        W::KeyF => Some(KeyCode::F),
        W::KeyG => Some(KeyCode::G),
        W::KeyH => Some(KeyCode::H),
        W::KeyI => Some(KeyCode::I),
        W::KeyJ => Some(KeyCode::J),
        W::KeyK => Some(KeyCode::K),
        W::KeyL => Some(KeyCode::L),
        W::KeyM => Some(KeyCode::M),
        W::KeyN => Some(KeyCode::N),
        W::KeyO => Some(KeyCode::O),
        W::KeyP => Some(KeyCode::P),
        W::KeyQ => Some(KeyCode::Q),
        W::KeyR => Some(KeyCode::R),
        W::KeyS => Some(KeyCode::S),
        W::KeyT => Some(KeyCode::T),
        W::KeyU => Some(KeyCode::U),
        W::KeyV => Some(KeyCode::V),
        W::KeyW => Some(KeyCode::W),
        W::KeyX => Some(KeyCode::X),
        W::KeyY => Some(KeyCode::Y),
        W::KeyZ => Some(KeyCode::Z),
        W::Digit0 => Some(KeyCode::Digit0),
        W::Digit1 => Some(KeyCode::Digit1),
        W::Digit2 => Some(KeyCode::Digit2),
        W::Digit3 => Some(KeyCode::Digit3),
        W::Digit4 => Some(KeyCode::Digit4),
        W::Digit5 => Some(KeyCode::Digit5),
        W::Digit6 => Some(KeyCode::Digit6),
        W::Digit7 => Some(KeyCode::Digit7),
        W::Digit8 => Some(KeyCode::Digit8),
        W::Digit9 => Some(KeyCode::Digit9),
        W::F1 => Some(KeyCode::F1),
        W::F2 => Some(KeyCode::F2),
        W::F3 => Some(KeyCode::F3),
        W::F4 => Some(KeyCode::F4),
        W::F5 => Some(KeyCode::F5),
        W::F6 => Some(KeyCode::F6),
        W::F7 => Some(KeyCode::F7),
        W::F8 => Some(KeyCode::F8),
        W::F9 => Some(KeyCode::F9),
        W::F10 => Some(KeyCode::F10),
        W::F11 => Some(KeyCode::F11),
        W::F12 => Some(KeyCode::F12),
        W::Space => Some(KeyCode::Space),
        W::Enter => Some(KeyCode::Enter),
        W::Escape => Some(KeyCode::Escape),
        W::Tab => Some(KeyCode::Tab),
        W::Backspace => Some(KeyCode::Backspace),
        W::Delete => Some(KeyCode::Delete),
        W::ArrowLeft => Some(KeyCode::ArrowLeft),
        W::ArrowRight => Some(KeyCode::ArrowRight),
        W::ArrowUp => Some(KeyCode::ArrowUp),
        W::ArrowDown => Some(KeyCode::ArrowDown),
        W::ShiftLeft => Some(KeyCode::ShiftLeft),
        W::ShiftRight => Some(KeyCode::ShiftRight),
        W::ControlLeft => Some(KeyCode::ControlLeft),
        W::ControlRight => Some(KeyCode::ControlRight),
        W::AltLeft => Some(KeyCode::AltLeft),
        W::AltRight => Some(KeyCode::AltRight),
        W::Minus => Some(KeyCode::Minus),
        W::Equal => Some(KeyCode::Equal),
        W::BracketLeft => Some(KeyCode::BracketLeft),
        W::BracketRight => Some(KeyCode::BracketRight),
        _ => None,
    }
}

/// Maps a `winit` mouse button into a RustForge [`MouseButton`].
#[must_use]
pub const fn map_mouse_button(button: winit::event::MouseButton) -> MouseButton {
    match button {
        winit::event::MouseButton::Left => MouseButton::Left,
        winit::event::MouseButton::Right => MouseButton::Right,
        winit::event::MouseButton::Middle => MouseButton::Middle,
        winit::event::MouseButton::Back => MouseButton::Back,
        winit::event::MouseButton::Forward => MouseButton::Forward,
        winit::event::MouseButton::Other(code) => MouseButton::Other(code),
    }
}

/// Feeds a `winit` [`WindowEvent`] into [`InputState`] if it represents keyboard, mouse,
/// scroll, or focus-loss input.
pub fn handle_window_input_event(input: &mut InputState, event: &WindowEvent) {
    match event {
        WindowEvent::KeyboardInput {
            event:
                KeyEvent {
                    physical_key: PhysicalKey::Code(winit_key),
                    state,
                    ..
                },
            ..
        } => {
            if let Some(key) = map_key_code(*winit_key) {
                match state {
                    ElementState::Pressed => input.on_key_pressed(key),
                    ElementState::Released => input.on_key_released(key),
                }
            }
        }
        WindowEvent::MouseInput { state, button, .. } => {
            let mapped = map_mouse_button(*button);
            match state {
                ElementState::Pressed => input.on_mouse_button_pressed(mapped),
                ElementState::Released => input.on_mouse_button_released(mapped),
            }
        }
        WindowEvent::CursorMoved { position, .. } => {
            input.on_mouse_moved(Vec2::new(position.x as f32, position.y as f32));
        }
        WindowEvent::MouseWheel { delta, .. } => {
            let scroll = match delta {
                MouseScrollDelta::LineDelta(x, y) => Vec2::new(*x, *y),
                MouseScrollDelta::PixelDelta(pos) => Vec2::new(pos.x as f32, pos.y as f32),
            };
            input.on_mouse_wheel(scroll);
        }
        WindowEvent::Focused(false) => {
            input.clear_all();
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_keys_and_mouse_buttons() {
        assert_eq!(map_key_code(winit::keyboard::KeyCode::KeyW), Some(KeyCode::W));
        assert_eq!(map_key_code(winit::keyboard::KeyCode::F2), Some(KeyCode::F2));
        assert_eq!(
            map_key_code(winit::keyboard::KeyCode::Escape),
            Some(KeyCode::Escape)
        );
        assert_eq!(
            map_mouse_button(winit::event::MouseButton::Left),
            MouseButton::Left
        );
        assert_eq!(
            map_mouse_button(winit::event::MouseButton::Other(7)),
            MouseButton::Other(7)
        );
    }
}
