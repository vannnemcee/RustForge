//! Typed error definitions for `rustforge-assets`.

use std::path::PathBuf;

use thiserror::Error;

/// Result alias using [`AssetError`].
pub type AssetResult<T> = Result<T, AssetError>;

/// Errors produced during asset loading, decoding, sprite sheet slicing, or glTF/GLB import.
#[derive(Debug, Error)]
pub enum AssetError {
    /// Filesystem I/O failure while reading or writing an asset file.
    #[error("I/O error for asset '{path}': {source}")]
    Io {
        /// Path that caused the I/O failure.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },

    /// Image decoding failure (PNG/JPG).
    #[error("failed to decode image asset: {0}")]
    ImageDecode(#[from] image::ImageError),

    /// glTF / GLB parsing or buffer import failure.
    #[error("failed to import glTF/GLB model: {0}")]
    GltfImport(#[from] gltf::Error),

    /// Imported glTF/GLB file contained no renderable triangle primitives.
    #[error("glTF/GLB model '{0}' contained no renderable triangle meshes")]
    EmptyModel(String),

    /// Texture width or height was zero or pixel buffer length did not match `w * h * 4`.
    #[error("invalid RGBA8 texture dimensions ({width}x{height}) for {byte_len} bytes")]
    InvalidTextureDimensions {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
        /// Actual byte length supplied.
        byte_len: usize,
    },

    /// Sprite sheet grid configuration had zero columns, rows, or texture dimensions.
    #[error("invalid sprite sheet grid: {0}")]
    InvalidSpriteSheetGrid(String),

    /// Requested sprite tile index or `(col, row)` was out of range.
    #[error("sprite sheet tile index {index} out of bounds (total tiles: {total})")]
    SpriteIndexOutOfBounds {
        /// Requested tile index.
        index: usize,
        /// Total available tiles in the sheet.
        total: usize,
    },

    /// Attempted to import an asset file with an unsupported extension.
    #[error("unsupported asset file type '{extension}' for '{path}'")]
    UnsupportedAssetType {
        /// Source file path.
        path: PathBuf,
        /// Detected extension string.
        extension: String,
    },
}
