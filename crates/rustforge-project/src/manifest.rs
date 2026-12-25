//! Versioned serializable project configuration (`rustforge.ron`), runtime settings,
//! and export/build settings for RustForge Engine.

use std::path::Path;

use rustforge_core::WorkspaceMode;
use serde::{Deserialize, Serialize};

use crate::error::{ProjectError, ProjectResult};

/// Current version of the RustForge `rustforge.ron` project manifest schema.
pub const PROJECT_FORMAT_VERSION: u32 = 1;

/// Standard filename for a RustForge project manifest at the project root.
pub const PROJECT_MANIFEST_FILENAME: &str = "rustforge.ron";

/// Target desktop platform for standalone game export (Milestone 15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TargetPlatform {
    /// 64-bit Windows desktop executable (`.exe`).
    #[default]
    WindowsX64,
    /// 64-bit Linux desktop binary (future verified target).
    LinuxX64,
}

impl TargetPlatform {
    /// Human-readable label for build UI.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WindowsX64 => "Windows x64 (.exe)",
            Self::LinuxX64 => "Linux x64 (Planned)",
        }
    }
}

/// Configurable export/build settings stored inside [`ProjectManifest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildSettings {
    /// Output standalone binary base name (without `.exe` extension).
    pub executable_name: String,
    /// Output directory relative to the project root (e.g., `"builds"`).
    pub output_dir: String,
    /// Target export platform.
    pub target_platform: TargetPlatform,
    /// Whether to package optimized release builds (`true`) or debug builds (`false`).
    pub release_mode: bool,
    /// Whether to bundle shared default engine shaders/assets alongside project assets.
    pub include_default_assets: bool,
}

impl Default for BuildSettings {
    fn default() -> Self {
        Self {
            executable_name: "rustforge_game".to_owned(),
            output_dir: "builds".to_owned(),
            target_platform: TargetPlatform::WindowsX64,
            release_mode: false,
            include_default_assets: true,
        }
    }
}

/// Runtime window, workspace, startup scene, and audio settings for a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectSettings {
    /// Window title displayed by the standalone game runtime.
    pub window_title: String,
    /// Default startup window width in logical pixels.
    pub window_width: u32,
    /// Default startup window height in logical pixels.
    pub window_height: u32,
    /// Preferred default workspace (`Mode2D` or `Mode3D`).
    pub default_workspace: WorkspaceMode,
    /// Relative path to the project's startup scene (e.g., `"scenes/main.ron"`).
    pub startup_scene: String,
    /// Enable vertical synchronization.
    pub vsync: bool,
    /// Default master audio volume (`0.0..=1.0`).
    pub master_volume: f32,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            window_title: "RustForge Game".to_owned(),
            window_width: 1280,
            window_height: 720,
            default_workspace: WorkspaceMode::Mode3D,
            startup_scene: "scenes/main.ron".to_owned(),
            vsync: true,
            master_volume: 0.8,
        }
    }
}

/// Top-level versioned project manifest serialized to `rustforge.ron`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectManifest {
    /// Manifest schema version (`PROJECT_FORMAT_VERSION`).
    pub format_version: u32,
    /// Human-readable project display name.
    pub name: String,
    /// Semantic project version string (e.g., `"0.1.0"`).
    pub version: String,
    /// Project author or studio name.
    pub author: String,
    /// Runtime and editor settings.
    pub settings: ProjectSettings,
    /// Build and export settings.
    pub build: BuildSettings,
    /// Registered scene paths relative to the project root.
    pub scenes: Vec<String>,
}

impl ProjectManifest {
    /// Creates a new valid [`ProjectManifest`] with sensible defaults for `name` and `default_workspace`.
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        author: impl Into<String>,
        default_workspace: WorkspaceMode,
    ) -> Self {
        let name_str = name.into();
        let slug = crate::manager::sanitize_slug(&name_str);
        Self {
            format_version: PROJECT_FORMAT_VERSION,
            name: name_str.clone(),
            version: "0.1.0".to_owned(),
            author: author.into(),
            settings: ProjectSettings {
                window_title: name_str,
                default_workspace,
                ..ProjectSettings::default()
            },
            build: BuildSettings {
                executable_name: if slug.is_empty() {
                    "rustforge_game".to_owned()
                } else {
                    slug
                },
                ..BuildSettings::default()
            },
            scenes: vec!["scenes/main.ron".to_owned()],
        }
    }

    /// Validates schema version and mandatory fields.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::UnsupportedVersion`] or [`ProjectError::InvalidName`].
    pub fn validate(&self) -> ProjectResult<()> {
        if self.format_version > PROJECT_FORMAT_VERSION || self.format_version == 0 {
            return Err(ProjectError::UnsupportedVersion {
                found: self.format_version,
                supported: PROJECT_FORMAT_VERSION,
            });
        }
        if self.name.trim().is_empty() {
            return Err(ProjectError::InvalidName(self.name.clone()));
        }
        Ok(())
    }

    /// Serializes this manifest to a pretty-printed RON string.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Serialize`] on formatting failure.
    pub fn to_ron_string(&self) -> ProjectResult<String> {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(|err| ProjectError::Serialize(err.to_string()))
    }

    /// Parses and validates a [`ProjectManifest`] from a RON string.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::Deserialize`] or validation errors.
    pub fn from_ron_str(raw: &str) -> ProjectResult<Self> {
        let parsed: Self =
            ron::from_str(raw).map_err(|err| ProjectError::Deserialize(err.to_string()))?;
        parsed.validate()?;
        Ok(parsed)
    }

    /// Saves this manifest to `path`.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError`] on serialization or filesystem failure.
    pub fn save_to_file(&self, path: impl AsRef<Path>) -> ProjectResult<()> {
        self.validate()?;
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|source| ProjectError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
        }
        let ron_text = self.to_ron_string()?;
        std::fs::write(path_ref, ron_text).map_err(|source| ProjectError::Io {
            path: path_ref.to_path_buf(),
            source,
        })
    }

    /// Loads and validates a [`ProjectManifest`] from `path`.
    ///
    /// # Errors
    ///
    /// Returns [`ProjectError::ManifestNotFound`], [`ProjectError::Io`], or parse errors.
    pub fn load_from_file(path: impl AsRef<Path>) -> ProjectResult<Self> {
        let path_ref = path.as_ref();
        if !path_ref.exists() {
            return Err(ProjectError::ManifestNotFound(path_ref.to_path_buf()));
        }
        let raw = std::fs::read_to_string(path_ref).map_err(|source| ProjectError::Io {
            path: path_ref.to_path_buf(),
            source,
        })?;
        Self::from_ron_str(&raw)
    }
}
