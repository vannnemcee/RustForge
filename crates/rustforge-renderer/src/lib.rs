//! Shared GPU rendering foundation (`wgpu` instance, adapter, device, queue, surface,
//! and frame clear/presentation lifecycle) for RustForge Engine.
//!
//! Both `rustforge-renderer-2d` (Milestone 4) and `rustforge-renderer-3d` (Milestone 5)
//! will build on top of [`GpuContext`] without duplicating GPU initialization or
//! swapchain management.

pub mod color;
pub mod context;
pub mod error;
pub mod viewport;

pub use color::ClearColor;
pub use context::GpuContext;
pub use error::{RendererError, RendererResult};
pub use viewport::ViewportTarget;

/// Re-export of `wgpu` for downstream rendering crates (`rustforge-renderer-2d`,
/// `rustforge-renderer-3d`, and `rustforge-editor`).
pub use wgpu;
