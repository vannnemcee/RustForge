//! Typed error definitions for `rustforge-scene`.

use std::path::PathBuf;

use thiserror::Error;

use crate::entity::Entity;

/// Result alias using [`SceneError`].
pub type SceneResult<T> = Result<T, SceneError>;

/// Errors produced during scene hierarchy operations or RON/JSON serialization.
#[derive(Debug, Error)]
pub enum SceneError {
    /// Referenced entity is dead or does not exist in the world.
    #[error("entity {0} does not exist or is no longer alive")]
    EntityNotFound(Entity),

    /// Attaching `child` under `parent` would introduce a cycle in the scene hierarchy.
    #[error("cannot parent {child} under {parent}: operation would create a hierarchy cycle")]
    CycleDetected {
        /// Entity being reparented.
        child: Entity,
        /// Target parent entity.
        parent: Entity,
    },

    /// Serialized scene referenced a parent index that is out of bounds.
    #[error("invalid parent index {parent_index} for entity #{entity_index} in scene document")]
    InvalidParentIndex {
        /// Serialized entity index.
        entity_index: usize,
        /// Out-of-bounds parent index.
        parent_index: usize,
    },

    /// Scene document declared an unsupported format version.
    #[error("unsupported scene format version {found} (supported: {supported})")]
    UnsupportedFormatVersion {
        /// Version found in the loaded document.
        found: u32,
        /// Version supported by this engine build.
        supported: u32,
    },

    /// Filesystem I/O failure while saving or loading a scene file.
    #[error("scene I/O error for '{path}': {source}")]
    Io {
        /// Target scene file path.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },

    /// Failed to serialize a scene into RON format.
    #[error("failed to serialize scene to RON: {0}")]
    RonSerialize(#[from] ron::Error),

    /// Failed to deserialize a scene from RON format.
    #[error("failed to deserialize scene from RON: {0}")]
    RonDeserialize(#[from] ron::error::SpannedError),

    /// Failed to serialize or deserialize a scene in JSON format.
    #[error("JSON scene serialization error: {0}")]
    Json(#[from] serde_json::Error),
}
