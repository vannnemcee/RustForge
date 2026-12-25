//! Shared keyboard, mouse, and logical action-mapping input subsystem for RustForge Engine.
//!
//! `rustforge-input` is decoupled from any specific windowing backend (`winit`) so both
//! interactive editor sessions and headless unit/runtime tests share the exact same API.

pub mod action;
pub mod key;
pub mod state;

pub use action::{ActionMap, InputBinding};
pub use key::{KeyCode, MouseButton};
pub use state::InputState;
