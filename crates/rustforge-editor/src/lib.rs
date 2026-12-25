//! RustForge Engine native editor crate and application entry point.
//!
//! Hosts the `winit` desktop window event loop, bridges window events into
//! `rustforge-input`, ticks `rustforge-core`'s `Time` and `Resources`, maintains the
//! active `rustforge-scene` [`rustforge_scene::World`], and renders via
//! `rustforge-renderer`'s [`rustforge_renderer::GpuContext`].

pub mod app;
pub mod asset_packs;
pub mod cli;
pub mod file_dialog;
pub mod history;
pub mod input_bridge;
pub mod recent_projects;
pub mod ui;

pub use app::{
    EditorApp, EditorError, clear_color_for_workspace, create_bootstrap_world,
    default_editor_actions,
};
pub use cli::{CliAction, LaunchOptions, parse_args};
