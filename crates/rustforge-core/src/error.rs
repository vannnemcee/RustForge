//! Shared error types for `rustforge-core`.

use thiserror::Error;

/// Result alias using [`CoreError`].
pub type CoreResult<T> = Result<T, CoreError>;

/// Errors produced by core RustForge configuration and initialization routines.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// Application title was empty or whitespace-only.
    #[error("application title must not be empty")]
    EmptyApplicationTitle,

    /// Requested window dimensions were zero.
    #[error("invalid window dimensions ({width}x{height}): width and height must be greater than zero")]
    InvalidWindowDimensions {
        /// Requested window width in pixels.
        width: u32,
        /// Requested window height in pixels.
        height: u32,
    },

    /// Failed to parse a log level string.
    #[error("invalid log level '{0}': expected one of error, warn, info, debug, trace")]
    InvalidLogLevel(String),

    /// Failed to parse a workspace mode string.
    #[error("invalid workspace mode '{0}': expected '2d' or '3d'")]
    InvalidWorkspaceMode(String),

    /// Failed to parse or install a `tracing` log filter.
    #[error("failed to configure logging filter: {0}")]
    LoggingFilter(String),
}
