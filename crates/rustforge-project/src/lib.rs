//! Project manifests (`rustforge.ron`), project/build settings, multi-scene management,
//! and project discovery for RustForge Engine.

pub mod error;
pub mod manager;
pub mod manifest;

pub use error::{ProjectError, ProjectResult};
pub use manager::{Project, ProjectManager, ProjectSummary, sanitize_slug};
pub use manifest::{
    BuildSettings, PROJECT_FORMAT_VERSION, PROJECT_MANIFEST_FILENAME, ProjectManifest,
    ProjectSettings, TargetPlatform,
};
