//! CPU-side RGBA8 image loading (PNG/JPG), saving, and procedural texture helpers.

use std::path::Path;

use crate::error::{AssetError, AssetResult};

/// Decoded 8-bit-per-channel RGBA texture data ready for GPU upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageData {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl ImageData {
    /// Constructs an [`ImageData`] from raw tightly-packed RGBA8 bytes.
    ///
    /// # Errors
    ///
    /// Returns [`AssetError::InvalidTextureDimensions`] if `width` or `height` is zero
    /// or `pixels.len() != width * height * 4`.
    pub fn from_rgba8(width: u32, height: u32, pixels: Vec<u8>) -> AssetResult<Self> {
        let expected_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .unwrap_or(usize::MAX);

        if width == 0 || height == 0 || pixels.len() != expected_len {
            return Err(AssetError::InvalidTextureDimensions {
                width,
                height,
                byte_len: pixels.len(),
            });
        }

        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Loads and decodes a PNG or JPG image from disk into RGBA8 pixels.
    ///
    /// # Errors
    ///
    /// Returns [`AssetError::Io`] or [`AssetError::ImageDecode`] on failure.
    pub fn load_from_file(path: impl AsRef<Path>) -> AssetResult<Self> {
        let path_ref = path.as_ref();
        let bytes = std::fs::read(path_ref).map_err(|source| AssetError::Io {
            path: path_ref.to_path_buf(),
            source,
        })?;
        Self::load_from_bytes(&bytes)
    }

    /// Decodes PNG or JPG bytes in memory into RGBA8 pixels.
    ///
    /// # Errors
    ///
    /// Returns [`AssetError::ImageDecode`] if the bytes are not a valid supported image.
    pub fn load_from_bytes(bytes: &[u8]) -> AssetResult<Self> {
        let decoded = image::load_from_memory(bytes)?.to_rgba8();
        let (width, height) = decoded.dimensions();
        Self::from_rgba8(width, height, decoded.into_raw())
    }

    /// Saves this RGBA8 image to disk as a PNG file (creating parent directories if needed).
    ///
    /// # Errors
    ///
    /// Returns [`AssetError::Io`] or [`AssetError::ImageDecode`] on failure.
    pub fn save_png(&self, path: impl AsRef<Path>) -> AssetResult<()> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|source| AssetError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
        }
        image::save_buffer(
            path_ref,
            &self.pixels,
            self.width,
            self.height,
            image::ColorType::Rgba8,
        )?;
        Ok(())
    }

    /// Creates a `1x1` opaque white texture (used as the default texture for untextured tinted sprites).
    #[must_use]
    pub fn solid_white() -> Self {
        Self {
            width: 1,
            height: 1,
            pixels: vec![255, 255, 255, 255],
        }
    }

    /// Generates a procedural RGBA8 checkerboard pattern texture.
    #[must_use]
    pub fn checkerboard(
        width: u32,
        height: u32,
        cell_size: u32,
        color_a: [u8; 4],
        color_b: [u8; 4],
    ) -> Self {
        let width = width.max(1);
        let height = height.max(1);
        let cell = cell_size.max(1);
        let mut pixels = Vec::with_capacity((width as usize) * (height as usize) * 4);

        for y in 0..height {
            for x in 0..width {
                let is_even = ((x / cell) + (y / cell)) % 2 == 0;
                pixels.extend_from_slice(if is_even { &color_a } else { &color_b });
            }
        }

        Self {
            width,
            height,
            pixels,
        }
    }

    /// Generates a crisp `64x64` (`2x2` grid of `32x32` tiles) pixel-art sprite sheet with
    /// transparent backgrounds for built-in 2D sprite sheet verification:
    /// - Tile 0 (top-left): Cyan gem / crystal diamond
    /// - Tile 1 (top-right): Golden coin with highlight
    /// - Tile 2 (bottom-left): Emerald slime character with eyes
    /// - Tile 3 (bottom-right): Crimson heart icon
    #[must_use]
    pub fn default_sprite_sheet() -> Self {
        let width = 64u32;
        let height = 64u32;
        let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];

        let mut set_px = |x: u32, y: u32, rgba: [u8; 4]| {
            if x < width && y < height {
                let idx = ((y * width + x) as usize) * 4;
                pixels[idx..idx + 4].copy_from_slice(&rgba);
            }
        };

        // Tile 0 (0..32, 0..32): Cyan diamond crystal
        for y in 0..32u32 {
            for x in 0..32u32 {
                let dx = (x as i32 - 16).abs();
                let dy = (y as i32 - 16).abs();
                let dist = dx + dy;
                if dist == 12 {
                    set_px(x, y, [20, 60, 95, 255]);
                } else if dist < 12 {
                    let color = if x < 16 && y < 16 {
                        [140, 245, 255, 255]
                    } else if x >= 16 && y >= 16 {
                        [35, 155, 210, 255]
                    } else {
                        [65, 210, 245, 255]
                    };
                    set_px(x, y, color);
                }
            }
        }

        // Tile 1 (32..64, 0..32): Golden coin
        for y in 0..32u32 {
            for x in 0..32u32 {
                let dx = x as i32 - 16;
                let dy = y as i32 - 16;
                let r2 = dx * dx + dy * dy;
                if (100..=144).contains(&r2) {
                    set_px(32 + x, y, [145, 90, 15, 255]);
                } else if r2 < 100 {
                    let is_inner = dx.abs() <= 2 && dy.abs() <= 6;
                    let color = if is_inner {
                        [255, 242, 165, 255]
                    } else if dx + dy < -4 {
                        [255, 224, 90, 255]
                    } else {
                        [235, 180, 40, 255]
                    };
                    set_px(32 + x, y, color);
                }
            }
        }

        // Tile 2 (0..32, 32..64): Emerald slime character
        for y in 0..32u32 {
            for x in 0..32u32 {
                let dx = (x as f32 - 16.0) / 12.0;
                let dy = (y as f32 - 19.0) / 10.0;
                let d2 = dx * dx + dy * dy;
                if d2 <= 1.0 && y <= 26 {
                    let is_border = d2 > 0.78 || y == 26;
                    let is_left_eye = (11..=13).contains(&x) && (16..=19).contains(&y);
                    let is_right_eye = (19..=21).contains(&x) && (16..=19).contains(&y);
                    let color = if is_border {
                        [20, 85, 45, 255]
                    } else if is_left_eye || is_right_eye {
                        [18, 22, 30, 255]
                    } else if y < 15 && x < 16 {
                        [135, 245, 155, 255]
                    } else {
                        [65, 205, 105, 255]
                    };
                    set_px(x, 32 + y, color);
                }
            }
        }

        // Tile 3 (32..64, 32..64): Crimson heart
        for y in 0..32u32 {
            for x in 0..32u32 {
                let nx = (x as f32 - 16.0) / 9.5;
                let ny = -(y as f32 - 16.0) / 9.5;
                let a = nx * nx + ny * ny - 1.0;
                let f = a * a * a - nx * nx * ny * ny * ny;
                if f <= 0.0 {
                    let color = if f > -0.18 {
                        [125, 20, 40, 255]
                    } else if nx < -0.1 && ny > 0.1 {
                        [255, 120, 145, 255]
                    } else {
                        [230, 50, 85, 255]
                    };
                    set_px(32 + x, 32 + y, color);
                }
            }
        }

        Self {
            width,
            height,
            pixels,
        }
    }

    /// Returns texture width in pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Returns texture height in pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Returns the tightly-packed RGBA8 pixel slice (`width * height * 4` bytes).
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_rgba8_buffer_length() {
        assert!(ImageData::from_rgba8(2, 2, vec![255; 16]).is_ok());
        assert!(ImageData::from_rgba8(0, 2, vec![]).is_err());
        assert!(ImageData::from_rgba8(2, 2, vec![255; 12]).is_err());
    }

    #[test]
    fn encodes_and_decodes_png_round_trip() {
        let sheet = ImageData::default_sprite_sheet();
        assert_eq!(sheet.width(), 64);
        assert_eq!(sheet.height(), 64);

        let mut encoded = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut encoded);
        image::ImageEncoder::write_image(
            encoder,
            sheet.pixels(),
            sheet.width(),
            sheet.height(),
            image::ExtendedColorType::Rgba8,
        )
        .expect("png encode");

        let decoded = ImageData::load_from_bytes(&encoded).expect("png decode");
        assert_eq!(decoded, sheet);
    }

    #[test]
    fn checkerboard_alternates_colors() {
        let img = ImageData::checkerboard(4, 4, 2, [255, 0, 0, 255], [0, 0, 255, 255]);
        assert_eq!(&img.pixels()[0..4], &[255, 0, 0, 255]);
        assert_eq!(&img.pixels()[8..12], &[0, 0, 255, 255]);
    }
}
