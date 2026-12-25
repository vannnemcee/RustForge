//! Typed error definitions for `rustforge-audio`.

use std::path::PathBuf;

use thiserror::Error;

/// Result alias using [`AudioError`].
pub type AudioResult<T> = Result<T, AudioError>;

/// Errors produced during audio device setup, sound file decoding, or playback.
#[derive(Debug, Error)]
pub enum AudioError {
    /// Audio backend (CPAL / OS audio device) failed to initialize.
    #[error("failed to initialize audio backend: {0}")]
    BackendInit(String),

    /// Filesystem I/O failure while reading or writing an audio asset.
    #[error("I/O error for audio file '{path}': {source}")]
    Io {
        /// File path that failed.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },

    /// Sound decoding failure (WAV/OGG/MP3/FLAC).
    #[error("failed to decode audio file '{path}': {message}")]
    LoadSound {
        /// Audio file path.
        path: PathBuf,
        /// Decoder error message.
        message: String,
    },

    /// Playback submission failed (for example, voice limit reached).
    #[error("failed to play sound '{clip}': {message}")]
    PlaySound {
        /// Clip key or path.
        clip: String,
        /// Kira playback error message.
        message: String,
    },

    /// Requested named audio clip was not loaded.
    #[error("audio clip '{0}' is not loaded")]
    ClipNotFound(String),
}
