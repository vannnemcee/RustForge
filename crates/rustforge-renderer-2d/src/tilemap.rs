//! 2D layered Tilemap system with grid snapping, painting/erasing, collision bounds,
//! and RON/JSON serialization.

use std::collections::BTreeMap;
use std::path::Path;

use rustforge_assets::SpriteSheet;
use rustforge_core::{Color, Transform, Vec2};
use serde::{Deserialize, Serialize};

use crate::error::{Renderer2DError, Renderer2DResult};
use crate::renderer::Renderer2D;
use crate::sprite::Sprite;
use crate::texture::TextureHandle;

/// A single painted tile cell inside a [`TileLayer`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TileCell {
    /// Row-major sprite index inside the tilemap's [`SpriteSheet`].
    pub tile_index: usize,
    /// Multiplicative RGBA tint for this tile.
    pub tint: Color,
    /// Horizontal flip flag.
    pub flip_x: bool,
    /// Vertical flip flag.
    pub flip_y: bool,
    /// Whether this individual tile generates a solid collision box.
    pub solid: bool,
}

impl TileCell {
    /// Creates a white-tinted, unflipped tile cell.
    #[must_use]
    pub const fn new(tile_index: usize, solid: bool) -> Self {
        Self {
            tile_index,
            tint: Color::WHITE,
            flip_x: false,
            flip_y: false,
            solid,
        }
    }

    /// Sets the multiplicative RGBA tint color.
    #[must_use]
    pub const fn with_tint(mut self, tint: Color) -> Self {
        self.tint = tint;
        self
    }
}

/// One named layer of sparse `(col, row)` tiles inside a [`Tilemap2D`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TileLayer {
    /// Human-readable layer name (e.g., `"Ground"`, `"Decoration"`).
    pub name: String,
    /// Sorting layer passed to [`Sprite::sorting_layer`].
    pub sorting_layer: i32,
    /// Whether this layer is rendered.
    pub visible: bool,
    /// Whether solid tiles in this layer emit physics collision boxes.
    pub collidable: bool,
    /// Deterministic sparse map from `(col, row)` grid coordinates to [`TileCell`].
    pub tiles: BTreeMap<(i32, i32), TileCell>,
}

impl TileLayer {
    /// Creates an empty tile layer.
    #[must_use]
    pub fn new(name: impl Into<String>, sorting_layer: i32, collidable: bool) -> Self {
        Self {
            name: name.into(),
            sorting_layer,
            visible: true,
            collidable,
            tiles: BTreeMap::new(),
        }
    }

    /// Paints or overwrites a tile at `(col, row)`.
    pub fn set_tile(&mut self, col: i32, row: i32, cell: TileCell) {
        self.tiles.insert((col, row), cell);
    }

    /// Erases and returns the tile at `(col, row)`, if present.
    pub fn clear_tile(&mut self, col: i32, row: i32) -> Option<TileCell> {
        self.tiles.remove(&(col, row))
    }

    /// Returns the tile at `(col, row)`, if present.
    #[must_use]
    pub fn get_tile(&self, col: i32, row: i32) -> Option<&TileCell> {
        self.tiles.get(&(col, row))
    }
}

/// Multi-layer 2D tilemap supporting painting, erasing, grid snapping, collision AABB
/// extraction, batched rendering via [`Renderer2D`], and RON/JSON persistence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tilemap2D {
    /// Display name of this tilemap.
    pub name: String,
    /// World-space size of a single tile cell `(width, height)`.
    pub tile_size: Vec2,
    /// World-space origin corresponding to the bottom-left corner of cell `(0, 0)`.
    pub origin: Vec2,
    /// Ordered list of tile layers.
    pub layers: Vec<TileLayer>,
}

impl Tilemap2D {
    /// Creates an empty tilemap with the given `tile_size` (clamped `>= 1.0`).
    #[must_use]
    pub fn new(name: impl Into<String>, tile_size: Vec2) -> Self {
        Self {
            name: name.into(),
            tile_size: Vec2::new(tile_size.x.max(1.0), tile_size.y.max(1.0)),
            origin: Vec2::ZERO,
            layers: Vec::new(),
        }
    }

    /// Appends a new [`TileLayer`] and returns its layer index.
    pub fn add_layer(
        &mut self,
        name: impl Into<String>,
        sorting_layer: i32,
        collidable: bool,
    ) -> usize {
        let idx = self.layers.len();
        self.layers
            .push(TileLayer::new(name, sorting_layer, collidable));
        idx
    }

    /// Paints a tile on `layer_index` at grid coordinates `(col, row)`.
    pub fn paint_tile(&mut self, layer_index: usize, col: i32, row: i32, cell: TileCell) -> bool {
        let Some(layer) = self.layers.get_mut(layer_index) else {
            return false;
        };
        layer.set_tile(col, row, cell);
        true
    }

    /// Erases the tile on `layer_index` at grid coordinates `(col, row)`.
    pub fn erase_tile(&mut self, layer_index: usize, col: i32, row: i32) -> Option<TileCell> {
        self.layers.get_mut(layer_index)?.clear_tile(col, row)
    }

    /// Looks up a tile on `layer_index` at `(col, row)`.
    #[must_use]
    pub fn get_tile(&self, layer_index: usize, col: i32, row: i32) -> Option<&TileCell> {
        self.layers.get(layer_index)?.get_tile(col, row)
    }

    /// Converts a world-space 2D coordinate into discrete grid coordinates `(col, row)`.
    #[must_use]
    pub fn world_to_cell(&self, world_pos: Vec2) -> (i32, i32) {
        let local = world_pos - self.origin;
        let col = (local.x / self.tile_size.x).floor() as i32;
        let row = (local.y / self.tile_size.y).floor() as i32;
        (col, row)
    }

    /// Converts discrete grid coordinates `(col, row)` into the world-space center of that cell.
    #[must_use]
    pub fn cell_to_world_center(&self, col: i32, row: i32) -> Vec2 {
        self.origin
            + Vec2::new(
                (col as f32 + 0.5) * self.tile_size.x,
                (row as f32 + 0.5) * self.tile_size.y,
            )
    }

    /// Snaps an arbitrary world position to the nearest tile cell center.
    #[must_use]
    pub fn snap_world_to_grid(&self, world_pos: Vec2) -> Vec2 {
        let (col, row) = self.world_to_cell(world_pos);
        self.cell_to_world_center(col, row)
    }

    /// Returns `(center, half_extents)` pairs in world space for every solid tile on
    /// every collidable layer (ready for Rapier2D static box collider generation).
    #[must_use]
    pub fn solid_tile_colliders(&self) -> Vec<(Vec2, Vec2)> {
        let half = self.tile_size * 0.5;
        let mut colliders = Vec::new();
        for layer in &self.layers {
            if !layer.collidable {
                continue;
            }
            for (&(col, row), cell) in &layer.tiles {
                if cell.solid {
                    colliders.push((self.cell_to_world_center(col, row), half));
                }
            }
        }
        colliders
    }

    /// Submits all visible tiles across all layers to [`Renderer2D`] as batched sprites.
    pub fn draw(
        &self,
        renderer: &mut Renderer2D,
        texture: TextureHandle,
        sheet: &SpriteSheet,
    ) {
        for layer in &self.layers {
            if !layer.visible {
                continue;
            }
            for (&(col, row), cell) in &layer.tiles {
                let Ok(uv_rect) = sheet.uv_rect(cell.tile_index) else {
                    continue;
                };
                let center = self.cell_to_world_center(col, row);
                let sprite = Sprite::new(texture, self.tile_size)
                    .with_color(cell.tint)
                    .with_uv_rect(uv_rect)
                    .with_layer_order(layer.sorting_layer, 0)
                    .with_flip(cell.flip_x, cell.flip_y);
                renderer.draw_sprite(Transform::from_xy(center.x, center.y), sprite);
            }
        }
    }

    /// Returns total number of painted tiles across all layers.
    #[must_use]
    pub fn total_tile_count(&self) -> usize {
        self.layers.iter().map(|l| l.tiles.len()).sum()
    }

    /// Serializes this tilemap to pretty-printed RON.
    ///
    /// # Errors
    ///
    /// Returns [`Renderer2DError::RonSerialize`] on failure.
    pub fn to_ron_string(&self) -> Renderer2DResult<String> {
        let pretty = ron::ser::PrettyConfig::new()
            .depth_limit(5)
            .separate_tuple_members(false);
        Ok(ron::ser::to_string_pretty(self, pretty)?)
    }

    /// Deserializes a tilemap from a RON string.
    ///
    /// # Errors
    ///
    /// Returns [`Renderer2DError::RonDeserialize`] on failure.
    pub fn from_ron_str(source: &str) -> Renderer2DResult<Self> {
        Ok(ron::from_str(source)?)
    }

    /// Saves this tilemap to `path` (`.json` -> JSON, otherwise RON).
    ///
    /// # Errors
    ///
    /// Returns [`Renderer2DError`] on I/O or serialization failure.
    pub fn save_to_file(&self, path: impl AsRef<Path>) -> Renderer2DResult<()> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|source| Renderer2DError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
        }
        let is_json = path_ref
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("json"));
        let content = if is_json {
            serde_json::to_string_pretty(self)?
        } else {
            self.to_ron_string()?
        };
        std::fs::write(path_ref, content).map_err(|source| Renderer2DError::Io {
            path: path_ref.to_path_buf(),
            source,
        })?;
        Ok(())
    }

    /// Loads a tilemap from `path` (`.json` -> JSON, otherwise RON).
    ///
    /// # Errors
    ///
    /// Returns [`Renderer2DError`] on I/O or deserialization failure.
    pub fn load_from_file(path: impl AsRef<Path>) -> Renderer2DResult<Self> {
        let path_ref = path.as_ref();
        let content = std::fs::read_to_string(path_ref).map_err(|source| Renderer2DError::Io {
            path: path_ref.to_path_buf(),
            source,
        })?;
        let is_json = path_ref
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("json"));
        if is_json {
            Ok(serde_json::from_str(&content)?)
        } else {
            Self::from_ron_str(&content)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paints_erases_snaps_and_extracts_colliders() {
        let mut map = Tilemap2D::new("Level 1", Vec2::splat(32.0));
        let ground = map.add_layer("Ground", 0, true);
        let decor = map.add_layer("Decor", 1, false);

        assert!(map.paint_tile(ground, 0, 0, TileCell::new(0, true)));
        assert!(map.paint_tile(ground, 1, 0, TileCell::new(1, true)));
        assert!(map.paint_tile(decor, 1, 1, TileCell::new(2, true)));

        assert_eq!(map.total_tile_count(), 3);
        assert_eq!(map.world_to_cell(Vec2::new(35.0, 10.0)), (1, 0));
        assert_eq!(map.snap_world_to_grid(Vec2::new(35.0, 10.0)), Vec2::new(48.0, 16.0));

        // Only collidable ground layer emits colliders (2 solid tiles)
        let colliders = map.solid_tile_colliders();
        assert_eq!(colliders.len(), 2);
        assert_eq!(colliders[0], (Vec2::new(16.0, 16.0), Vec2::splat(16.0)));

        // Erase tile
        assert!(map.erase_tile(ground, 1, 0).is_some());
        assert_eq!(map.solid_tile_colliders().len(), 1);
    }

    #[test]
    fn round_trips_tilemap_through_ron() {
        let mut map = Tilemap2D::new("Platformer Map", Vec2::splat(48.0));
        let g = map.add_layer("Floor", 0, true);
        map.paint_tile(g, -2, -1, TileCell::new(0, true));
        map.paint_tile(g, 3, 2, TileCell::new(3, false).with_tint(Color::GREEN));

        let ron = map.to_ron_string().expect("serialize tilemap");
        let loaded = Tilemap2D::from_ron_str(&ron).expect("deserialize tilemap");
        assert_eq!(loaded, map);
    }
}
