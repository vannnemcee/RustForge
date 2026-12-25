//! Sprite sheet grid descriptor and normalized UV rectangle slicing.

use rustforge_core::Rect;

use crate::error::{AssetError, AssetResult};

/// Describes a uniform grid of sprite frames inside a single texture atlas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteSheet {
    texture_width: u32,
    texture_height: u32,
    columns: u32,
    rows: u32,
    tile_width: u32,
    tile_height: u32,
    padding_x: u32,
    padding_y: u32,
    margin_x: u32,
    margin_y: u32,
}

impl SpriteSheet {
    /// Creates a tightly-packed uniform grid sprite sheet covering the full texture.
    ///
    /// # Errors
    ///
    /// Returns [`AssetError::InvalidSpriteSheetGrid`] if any dimension or count is zero.
    pub fn from_grid(
        texture_width: u32,
        texture_height: u32,
        columns: u32,
        rows: u32,
    ) -> AssetResult<Self> {
        if texture_width == 0 || texture_height == 0 || columns == 0 || rows == 0 {
            return Err(AssetError::InvalidSpriteSheetGrid(
                "texture dimensions, columns, and rows must all be greater than zero".to_owned(),
            ));
        }

        let tile_width = texture_width / columns;
        let tile_height = texture_height / rows;
        if tile_width == 0 || tile_height == 0 {
            return Err(AssetError::InvalidSpriteSheetGrid(
                "columns/rows exceed texture pixel dimensions".to_owned(),
            ));
        }

        Ok(Self {
            texture_width,
            texture_height,
            columns,
            rows,
            tile_width,
            tile_height,
            padding_x: 0,
            padding_y: 0,
            margin_x: 0,
            margin_y: 0,
        })
    }

    /// Creates a sprite sheet with explicit pixel tile size, outer margin, and inter-tile padding.
    ///
    /// # Errors
    ///
    /// Returns [`AssetError::InvalidSpriteSheetGrid`] if parameters are zero or exceed the texture.
    #[allow(clippy::too_many_arguments)]
    pub fn with_spacing(
        texture_width: u32,
        texture_height: u32,
        columns: u32,
        rows: u32,
        tile_width: u32,
        tile_height: u32,
        padding_x: u32,
        padding_y: u32,
        margin_x: u32,
        margin_y: u32,
    ) -> AssetResult<Self> {
        if texture_width == 0
            || texture_height == 0
            || columns == 0
            || rows == 0
            || tile_width == 0
            || tile_height == 0
        {
            return Err(AssetError::InvalidSpriteSheetGrid(
                "texture dimensions, grid counts, and tile sizes must be greater than zero"
                    .to_owned(),
            ));
        }

        let required_w = margin_x + columns * tile_width + (columns - 1) * padding_x;
        let required_h = margin_y + rows * tile_height + (rows - 1) * padding_y;
        if required_w > texture_width || required_h > texture_height {
            return Err(AssetError::InvalidSpriteSheetGrid(format!(
                "grid requires {required_w}x{required_h} px, exceeding texture {texture_width}x{texture_height} px"
            )));
        }

        Ok(Self {
            texture_width,
            texture_height,
            columns,
            rows,
            tile_width,
            tile_height,
            padding_x,
            padding_y,
            margin_x,
            margin_y,
        })
    }

    /// Returns the total number of sprite cells (`columns * rows`).
    #[must_use]
    pub const fn tile_count(&self) -> usize {
        (self.columns as usize) * (self.rows as usize)
    }

    /// Returns the number of grid columns.
    #[must_use]
    pub const fn columns(&self) -> u32 {
        self.columns
    }

    /// Returns the number of grid rows.
    #[must_use]
    pub const fn rows(&self) -> u32 {
        self.rows
    }

    /// Returns the tile pixel dimensions `(width, height)`.
    #[must_use]
    pub const fn tile_size(&self) -> (u32, u32) {
        (self.tile_width, self.tile_height)
    }

    /// Computes the normalized UV [`Rect`] (`0.0..=1.0`) for row-major tile `index`.
    ///
    /// # Errors
    ///
    /// Returns [`AssetError::SpriteIndexOutOfBounds`] if `index >= self.tile_count()`.
    pub fn uv_rect(&self, index: usize) -> AssetResult<Rect> {
        let total = self.tile_count();
        if index >= total {
            return Err(AssetError::SpriteIndexOutOfBounds { index, total });
        }

        let col = (index as u32) % self.columns;
        let row = (index as u32) / self.columns;
        self.uv_rect_grid(col, row)
    }

    /// Computes the normalized UV [`Rect`] (`0.0..=1.0`) for `(col, row)`.
    ///
    /// # Errors
    ///
    /// Returns [`AssetError::SpriteIndexOutOfBounds`] if `col >= columns` or `row >= rows`.
    pub fn uv_rect_grid(&self, col: u32, row: u32) -> AssetResult<Rect> {
        if col >= self.columns || row >= self.rows {
            return Err(AssetError::SpriteIndexOutOfBounds {
                index: (row * self.columns + col) as usize,
                total: self.tile_count(),
            });
        }

        let px_x = self.margin_x + col * (self.tile_width + self.padding_x);
        let px_y = self.margin_y + row * (self.tile_height + self.padding_y);

        let inv_w = 1.0 / (self.texture_width as f32);
        let inv_h = 1.0 / (self.texture_height as f32);

        Ok(Rect::new(
            (px_x as f32) * inv_w,
            (px_y as f32) * inv_h,
            (self.tile_width as f32) * inv_w,
            (self.tile_height as f32) * inv_h,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_uniform_2x2_grid_correctly() {
        let sheet = SpriteSheet::from_grid(64, 64, 2, 2).expect("valid 2x2 sheet");
        assert_eq!(sheet.tile_count(), 4);
        assert_eq!(sheet.tile_size(), (32, 32));

        assert_eq!(sheet.uv_rect(0).expect("tile 0"), Rect::new(0.0, 0.0, 0.5, 0.5));
        assert_eq!(sheet.uv_rect(1).expect("tile 1"), Rect::new(0.5, 0.0, 0.5, 0.5));
        assert_eq!(sheet.uv_rect(2).expect("tile 2"), Rect::new(0.0, 0.5, 0.5, 0.5));
        assert_eq!(sheet.uv_rect(3).expect("tile 3"), Rect::new(0.5, 0.5, 0.5, 0.5));
        assert!(sheet.uv_rect(4).is_err());
    }

    #[test]
    fn respects_margin_and_padding() {
        let sheet = SpriteSheet::with_spacing(100, 100, 2, 2, 40, 40, 4, 4, 2, 2)
            .expect("valid spaced sheet");
        let uv = sheet.uv_rect_grid(1, 1).expect("tile (1,1)");
        assert!((uv.x - 0.46).abs() < 1e-5);
        assert!((uv.y - 0.46).abs() < 1e-5);
        assert!((uv.width - 0.40).abs() < 1e-5);
        assert!((uv.height - 0.40).abs() < 1e-5);
    }
}
