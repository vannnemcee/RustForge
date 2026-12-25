//! 2D sprite component descriptor with sorting layers, Z-order, UV slicing, tinting, and flipping.

use rustforge_core::{Color, Rect, Transform, Vec2};

use crate::texture::TextureHandle;

/// Renderable 2D sprite component (usable directly inside `rustforge-scene::World`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sprite {
    /// GPU texture handle to sample.
    pub texture: TextureHandle,
    /// Sprite quad dimensions in world units (pixels at `zoom = 1.0`).
    pub size: Vec2,
    /// Multiplicative RGBA tint (controls color modulation and alpha transparency).
    pub color: Color,
    /// Normalized UV rectangle (`0.0..=1.0`), e.g. from [`rustforge_assets::SpriteSheet::uv_rect`].
    pub uv_rect: Rect,
    /// Coarse render layer sorted ascending (`0` drawn behind `1`, etc.).
    pub sorting_layer: i32,
    /// Fine draw order within the same `sorting_layer`, sorted ascending.
    pub z_order: i32,
    /// Horizontally mirrors the sprite UV coordinates when `true`.
    pub flip_x: bool,
    /// Vertically mirrors the sprite UV coordinates when `true`.
    pub flip_y: bool,
    /// Normalized anchor pivot (`(0.5, 0.5)` = centered, `(0.0, 0.0)` = bottom-left).
    pub pivot: Vec2,
}

impl Sprite {
    /// Creates a centered white-tinted sprite covering the full texture (`Rect::UNIT`).
    #[must_use]
    pub const fn new(texture: TextureHandle, size: Vec2) -> Self {
        Self {
            texture,
            size,
            color: Color::WHITE,
            uv_rect: Rect::UNIT,
            sorting_layer: 0,
            z_order: 0,
            flip_x: false,
            flip_y: false,
            pivot: Vec2::new(0.5, 0.5),
        }
    }

    /// Sets the multiplicative RGBA tint color.
    #[must_use]
    pub const fn with_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    /// Sets the normalized UV region (for sprite sheets).
    #[must_use]
    pub const fn with_uv_rect(mut self, uv_rect: Rect) -> Self {
        self.uv_rect = uv_rect;
        self
    }

    /// Sets the sorting layer and fine Z-order.
    #[must_use]
    pub const fn with_layer_order(mut self, sorting_layer: i32, z_order: i32) -> Self {
        self.sorting_layer = sorting_layer;
        self.z_order = z_order;
        self
    }

    /// Sets horizontal and vertical flip flags.
    #[must_use]
    pub const fn with_flip(mut self, flip_x: bool, flip_y: bool) -> Self {
        self.flip_x = flip_x;
        self.flip_y = flip_y;
        self
    }

    /// Sets the normalized pivot anchor (`0.0..=1.0`).
    #[must_use]
    pub const fn with_pivot(mut self, pivot: Vec2) -> Self {
        self.pivot = pivot;
        self
    }
}

/// Pair of spatial [`Transform`] and [`Sprite`] queued for 2D batch rendering.
#[derive(Debug, Clone, Copy)]
pub struct SpriteDrawCommand {
    /// World transform of the sprite.
    pub transform: Transform,
    /// Sprite visual attributes and sorting metadata.
    pub sprite: Sprite,
}
