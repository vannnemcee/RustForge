//! Typed error definitions for `rustforge-renderer-2d`.

use std::path::PathBuf;

use rustforge_assets::AssetError;
use thiserror::Error;

/// Result alias using [`Renderer2DError`].
pub type Renderer2DResult<T> = Result<T, Renderer2DError>;

/// Errors returned by 2D texture loading, tilemap persistence, or rendering setup routines.
#[derive(Debug, Error)]
pub enum Renderer2DError {
    /// Failed to load or decode a 2D image or sprite sheet asset.
    #[error(transparent)]
    Asset(#[from] AssetError),

    /// Filesystem I/O failure while saving or loading a tilemap.
    #[error("2D asset/tilemap I/O error for '{path}': {source}")]
    Io {
        /// File path that failed.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },

    /// Failed to serialize a tilemap to RON.
    #[error("failed to serialize tilemap to RON: {0}")]
    RonSerialize(#[from] ron::Error),

    /// Failed to deserialize a tilemap from RON.
    #[error("failed to deserialize tilemap from RON: {0}")]
    RonDeserialize(#[from] ron::error::SpannedError),

    /// Failed to serialize or deserialize a tilemap in JSON.
    #[error("JSON tilemap serialization error: {0}")]
    Json(#[from] serde_json::Error),
}
