//! Typed error definitions for `rustforge-runtime`.

use rustforge_scene::SceneError;
use thiserror::Error;

/// Result alias using [`RuntimeError`].
pub type RuntimeResult<T> = Result<T, RuntimeError>;

/// Errors produced when starting, stepping, or stopping a [`crate::GameRuntime`] session.
#[derive(Debug, Error)]
pub enum RuntimeError {
    /// Failed to clone or restore a scene snapshot during Play/Stop transition.
    #[error("runtime scene snapshot error: {0}")]
    SceneSnapshot(#[from] SceneError),
}
