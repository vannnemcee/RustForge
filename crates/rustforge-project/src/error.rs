//! Typed error definitions for `rustforge-project`.

use std::path::PathBuf;

use rustforge_scene::SceneError;
use thiserror::Error;

/// Result alias using [`ProjectError`].
pub type ProjectResult<T> = Result<T, ProjectError>;

/// Errors produced when creating, opening, validating, or saving RustForge projects.
#[derive(Debug, Error)]
pub enum ProjectError {
    /// Filesystem I/O failure.
    #[error("project I/O error at '{path}': {source}")]
    Io {
        /// File or directory path that failed.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },

    /// RON manifest serialization failure.
    #[error("failed to serialize project manifest: {0}")]
    Serialize(String),

    /// RON manifest deserialization failure.
    #[error("failed to parse project manifest: {0}")]
    Deserialize(String),

    /// Manifest format version is newer than supported by this engine build.
    #[error("unsupported project format version {found} (max supported: {supported})")]
    UnsupportedVersion {
        /// Version read from file.
        found: u32,
        /// Maximum supported version.
        supported: u32,
    },

    /// Project or scene name was empty or invalid.
    #[error("invalid project or scene name: '{0}'")]
    InvalidName(String),

    /// Project directory already contains a manifest.
    #[error("project already exists at '{0}'")]
    AlreadyExists(PathBuf),

    /// Expected `rustforge.ron` manifest was missing.
    #[error("project manifest not found at '{0}'")]
    ManifestNotFound(PathBuf),

    /// Underlying scene serialization error.
    #[error(transparent)]
    Scene(#[from] SceneError),
}
