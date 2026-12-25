//! Project manifests (`rustforge.ron`), project/build settings, multi-scene management,
//! and project discovery for RustForge Engine.

pub mod error;
pub mod export;
pub mod manager;
pub mod manifest;
pub mod templates;

pub use error::{ProjectError, ProjectResult};
pub use export::{ExportLogEntry, ExportLogLevel, ExportOptions, ExportPipeline, ExportReport};
pub use manager::{Project, ProjectManager, ProjectSummary, sanitize_slug};
pub use manifest::{
    BuildSettings, PROJECT_FORMAT_VERSION, PROJECT_MANIFEST_FILENAME, ProjectManifest,
    ProjectSettings, TargetPlatform,
};
pub use templates::ProjectTemplate;
