//! Typed error definitions for `rustforge-renderer`.

use thiserror::Error;

/// Result alias using [`RendererError`].
pub type RendererResult<T> = Result<T, RendererError>;

/// Errors returned during GPU initialization, surface configuration, or frame rendering.
#[derive(Debug, Error)]
pub enum RendererError {
    /// Initial surface dimensions were invalid (zero width or height).
    #[error("invalid initial surface dimensions ({width}x{height}): width and height must be greater than zero")]
    InvalidDimensions {
        /// Surface width in physical pixels.
        width: u32,
        /// Surface height in physical pixels.
        height: u32,
    },

    /// Failed to create a `wgpu` rendering surface for the target window.
    #[error("failed to create GPU surface: {0}")]
    CreateSurface(#[from] wgpu::CreateSurfaceError),

    /// No compatible GPU adapter was found for the target surface.
    #[error("no compatible GPU adapter found (ensure GPU drivers support DirectX 12 or Vulkan)")]
    AdapterNotFound,

    /// Failed to request a logical GPU device and command queue from the adapter.
    #[error("failed to request GPU device: {0}")]
    RequestDevice(#[from] wgpu::RequestDeviceError),

    /// The selected GPU adapter reported no supported surface formats or alpha modes.
    #[error("selected GPU adapter reported an incompatible surface configuration")]
    UnsupportedSurface,

    /// Failed to acquire the next swapchain frame from the surface.
    #[error("failed to acquire swapchain texture: {0}")]
    SurfaceAcquire(#[from] wgpu::SurfaceError),
}
