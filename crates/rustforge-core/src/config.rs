//! Engine metadata, workspace mode, log verbosity, and startup configuration.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};

/// Default window title for RustForge Engine.
pub const DEFAULT_APP_TITLE: &str = "RustForge Engine";

/// Default initial window width in logical pixels.
pub const DEFAULT_WINDOW_WIDTH: u32 = 1280;

/// Default initial window height in logical pixels.
pub const DEFAULT_WINDOW_HEIGHT: u32 = 720;

/// Compile-time metadata describing the current RustForge Engine build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineInfo {
    /// Engine display name.
    pub name: &'static str,
    /// Semantic version string from Cargo metadata.
    pub version: &'static str,
    /// Target operating system (e.g., `"windows"`, `"linux"`).
    pub target_os: &'static str,
    /// Target CPU architecture (e.g., `"x86_64"`, `"aarch64"`).
    pub target_arch: &'static str,
}

impl EngineInfo {
    /// Returns metadata for the currently compiled engine binary.
    #[must_use]
    pub const fn current() -> Self {
        Self {
            name: DEFAULT_APP_TITLE,
            version: env!("CARGO_PKG_VERSION"),
            target_os: std::env::consts::OS,
            target_arch: std::env::consts::ARCH,
        }
    }
}

impl fmt::Display for EngineInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} v{} ({}-{})",
            self.name, self.version, self.target_os, self.target_arch
        )
    }
}

/// Active editing and scene workflow mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WorkspaceMode {
    /// 2D orthographic workflow (sprites, tilemaps, 2D physics).
    Mode2D,
    /// 3D perspective workflow (meshes, PBR materials, 3D physics).
    #[default]
    Mode3D,
}

impl fmt::Display for WorkspaceMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mode2D => f.write_str("2D"),
            Self::Mode3D => f.write_str("3D"),
        }
    }
}

impl FromStr for WorkspaceMode {
    type Err = CoreError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "2d" => Ok(Self::Mode2D),
            "3d" => Ok(Self::Mode3D),
            _ => Err(CoreError::InvalidWorkspaceMode(value.to_owned())),
        }
    }
}

/// Log verbosity level used by [`crate::logging::init_logging`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogLevel {
    /// Only fatal and recoverable errors.
    Error,
    /// Errors and warnings.
    Warn,
    /// High-level lifecycle and operational logs (default).
    #[default]
    Info,
    /// Detailed subsystem debugging output.
    Debug,
    /// Very verbose diagnostic tracing.
    Trace,
}

impl LogLevel {
    /// Returns the lowercase filter directive accepted by `tracing-subscriber`.
    #[must_use]
    pub const fn as_filter_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_filter_str())
    }
}

impl FromStr for LogLevel {
    type Err = CoreError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "error" => Ok(Self::Error),
            "warn" | "warning" => Ok(Self::Warn),
            "info" => Ok(Self::Info),
            "debug" => Ok(Self::Debug),
            "trace" => Ok(Self::Trace),
            _ => Err(CoreError::InvalidLogLevel(value.to_owned())),
        }
    }
}

/// Startup configuration for a RustForge application instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineConfig {
    /// Application or window title.
    pub app_title: String,
    /// Initial window width in logical pixels.
    pub window_width: u32,
    /// Initial window height in logical pixels.
    pub window_height: u32,
    /// Initial workspace mode (`2D` or `3D`).
    pub default_workspace: WorkspaceMode,
    /// Default logging verbosity when `RUST_LOG` is unset.
    pub log_level: LogLevel,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            app_title: DEFAULT_APP_TITLE.to_owned(),
            window_width: DEFAULT_WINDOW_WIDTH,
            window_height: DEFAULT_WINDOW_HEIGHT,
            default_workspace: WorkspaceMode::default(),
            log_level: LogLevel::default(),
        }
    }
}

impl EngineConfig {
    /// Creates a new configuration with default values.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Validates configuration invariants before engine initialization.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::EmptyApplicationTitle`] if `app_title` is blank, or
    /// [`CoreError::InvalidWindowDimensions`] if either dimension is zero.
    pub fn validate(&self) -> CoreResult<()> {
        if self.app_title.trim().is_empty() {
            return Err(CoreError::EmptyApplicationTitle);
        }
        if self.window_width == 0 || self.window_height == 0 {
            return Err(CoreError::InvalidWindowDimensions {
                width: self.window_width,
                height: self.window_height,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_info_populates_version_and_name() {
        let info = EngineInfo::current();
        assert_eq!(info.name, DEFAULT_APP_TITLE);
        assert!(!info.version.is_empty());
        assert!(!info.target_os.is_empty());
        assert!(!info.target_arch.is_empty());
        assert!(info.to_string().contains(info.version));
    }

    #[test]
    fn default_config_is_valid() {
        let config = EngineConfig::default();
        assert_eq!(config.validate(), Ok(()));
        assert_eq!(config.window_width, DEFAULT_WINDOW_WIDTH);
        assert_eq!(config.window_height, DEFAULT_WINDOW_HEIGHT);
        assert_eq!(config.default_workspace, WorkspaceMode::Mode3D);
        assert_eq!(config.log_level, LogLevel::Info);
    }

    #[test]
    fn config_rejects_empty_title() {
        let config = EngineConfig {
            app_title: "   ".to_owned(),
            ..EngineConfig::default()
        };
        assert_eq!(config.validate(), Err(CoreError::EmptyApplicationTitle));
    }

    #[test]
    fn config_rejects_zero_dimensions() {
        let config = EngineConfig {
            window_width: 0,
            window_height: 720,
            ..EngineConfig::default()
        };
        assert_eq!(
            config.validate(),
            Err(CoreError::InvalidWindowDimensions {
                width: 0,
                height: 720,
            })
        );
    }

    #[test]
    fn parses_workspace_mode_case_insensitively() {
        assert_eq!("2d".parse::<WorkspaceMode>(), Ok(WorkspaceMode::Mode2D));
        assert_eq!(" 3D ".parse::<WorkspaceMode>(), Ok(WorkspaceMode::Mode3D));
        assert!(matches!(
            "4d".parse::<WorkspaceMode>(),
            Err(CoreError::InvalidWorkspaceMode(_))
        ));
    }

    #[test]
    fn parses_log_level_variants() {
        assert_eq!("error".parse::<LogLevel>(), Ok(LogLevel::Error));
        assert_eq!("WARNING".parse::<LogLevel>(), Ok(LogLevel::Warn));
        assert_eq!("info".parse::<LogLevel>(), Ok(LogLevel::Info));
        assert_eq!("Debug".parse::<LogLevel>(), Ok(LogLevel::Debug));
        assert_eq!("trace".parse::<LogLevel>(), Ok(LogLevel::Trace));
        assert!(matches!(
            "verbose".parse::<LogLevel>(),
            Err(CoreError::InvalidLogLevel(_))
        ));
    }
}
