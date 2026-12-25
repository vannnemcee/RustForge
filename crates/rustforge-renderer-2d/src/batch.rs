//! CPU-side 2D sprite sorting, quad geometry generation, and texture-coalesced batching.

use bytemuck::{Pod, Zeroable};
use rustforge_core::{Transform, Vec3};
use rustforge_renderer::wgpu;

use crate::sprite::{Sprite, SpriteDrawCommand};
use crate::texture::TextureHandle;

/// GPU vertex layout for 2D batched sprite quads.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SpriteVertex {
    /// World-space vertex position `[x, y, z]`.
    pub position: [f32; 3],
    /// Normalized texture coordinates `[u, v]`.
    pub uv: [f32; 2],
    /// Linear RGBA tint `[r, g, b, a]`.
    pub color: [f32; 4],
}

impl SpriteVertex {
    const ATTRIBUTES: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x2,
        2 => Float32x4,
    ];

    /// Returns the `wgpu::VertexBufferLayout` describing [`SpriteVertex`].
    #[must_use]
    pub fn buffer_layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

/// Contiguous slice of the shared index buffer sharing a single [`TextureHandle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpriteBatch {
    /// Texture bound for this draw call.
    pub texture: TextureHandle,
    /// First index in the shared index buffer.
    pub index_offset: u32,
    /// Number of indices (`6 * sprite_count`) to draw.
    pub index_count: u32,
}

/// Summary metrics for the most recently prepared 2D frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BatchStats {
    /// Total number of sprites submitted this frame.
    pub sprite_count: usize,
    /// Total number of coalesced GPU draw calls issued.
    pub draw_calls: usize,
    /// Total number of generated vertices (`4 * sprite_count`).
    pub vertex_count: usize,
    /// Total number of generated indices (`6 * sprite_count`).
    pub index_count: usize,
}

/// Collects 2D sprites, sorts them by `(sorting_layer, z_order, texture)`, and builds
/// coalesced vertex/index buffers to minimize GPU draw calls.
#[derive(Debug, Default)]
pub struct SpriteBatcher {
    commands: Vec<SpriteDrawCommand>,
    vertices: Vec<SpriteVertex>,
    indices: Vec<u32>,
    batches: Vec<SpriteBatch>,
}

impl SpriteBatcher {
    /// Creates an empty [`SpriteBatcher`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears queued commands and generated geometry from the previous frame while
    /// retaining allocated vector capacity.
    pub fn clear(&mut self) {
        self.commands.clear();
        self.vertices.clear();
        self.indices.clear();
        self.batches.clear();
    }

    /// Queues a sprite to be rendered this frame.
    pub fn push(&mut self, transform: Transform, sprite: Sprite) {
        self.commands.push(SpriteDrawCommand { transform, sprite });
    }

    /// Sorts queued sprites and constructs batched vertex/index buffers.
    pub fn build(&mut self) -> BatchStats {
        self.vertices.clear();
        self.indices.clear();
        self.batches.clear();

        if self.commands.is_empty() {
            return BatchStats::default();
        }

        // Stable sort preserves submission order for ties while grouping identical textures
        // within the same (sorting_layer, z_order) bucket into a single draw call.
        self.commands.sort_by_key(|cmd| {
            (
                cmd.sprite.sorting_layer,
                cmd.sprite.z_order,
                cmd.sprite.texture.index(),
                cmd.sprite.texture.generation(),
            )
        });

        self.vertices.reserve(self.commands.len() * 4);
        self.indices.reserve(self.commands.len() * 6);

        for cmd in &self.commands {
            let base_vertex =
                u32::try_from(self.vertices.len()).expect("2D sprite vertex count exceeded u32");
            let index_offset =
                u32::try_from(self.indices.len()).expect("2D sprite index count exceeded u32");

            emit_sprite_quad(cmd.transform, cmd.sprite, &mut self.vertices);

            self.indices.extend_from_slice(&[
                base_vertex,
                base_vertex + 1,
                base_vertex + 2,
                base_vertex,
                base_vertex + 2,
                base_vertex + 3,
            ]);

            if let Some(last) = self.batches.last_mut() {
                if last.texture == cmd.sprite.texture {
                    last.index_count += 6;
                    continue;
                }
            }

            self.batches.push(SpriteBatch {
                texture: cmd.sprite.texture,
                index_offset,
                index_count: 6,
            });
        }

        BatchStats {
            sprite_count: self.commands.len(),
            draw_calls: self.batches.len(),
            vertex_count: self.vertices.len(),
            index_count: self.indices.len(),
        }
    }

    /// Returns the generated vertex slice for GPU upload.
    #[must_use]
    pub fn vertices(&self) -> &[SpriteVertex] {
        &self.vertices
    }

    /// Returns the generated `u32` index slice for GPU upload.
    #[must_use]
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }

    /// Returns the coalesced texture batches to draw in order.
    #[must_use]
    pub fn batches(&self) -> &[SpriteBatch] {
        &self.batches
    }
}

fn emit_sprite_quad(transform: Transform, sprite: Sprite, out: &mut Vec<SpriteVertex>) {
    let min_x = -sprite.pivot.x * sprite.size.x;
    let max_x = (1.0 - sprite.pivot.x) * sprite.size.x;
    let min_y = -sprite.pivot.y * sprite.size.y;
    let max_y = (1.0 - sprite.pivot.y) * sprite.size.y;

    let local_corners = [
        Vec3::new(min_x, min_y, 0.0), // bottom-left
        Vec3::new(max_x, min_y, 0.0), // bottom-right
        Vec3::new(max_x, max_y, 0.0), // top-right
        Vec3::new(min_x, max_y, 0.0), // top-left
    ];

    let (u0, u1) = if sprite.flip_x {
        (sprite.uv_rect.x + sprite.uv_rect.width, sprite.uv_rect.x)
    } else {
        (sprite.uv_rect.x, sprite.uv_rect.x + sprite.uv_rect.width)
    };
    let (v_top, v_bottom) = if sprite.flip_y {
        (sprite.uv_rect.y + sprite.uv_rect.height, sprite.uv_rect.y)
    } else {
        (sprite.uv_rect.y, sprite.uv_rect.y + sprite.uv_rect.height)
    };

    let uvs = [
        [u0, v_bottom], // bottom-left
        [u1, v_bottom], // bottom-right
        [u1, v_top],    // top-right
        [u0, v_top],    // top-left
    ];

    let model = transform.to_mat4();
    let color = sprite.color.to_array();

    for (corner, uv) in local_corners.into_iter().zip(uvs) {
        let world = model.transform_point3(corner);
        out.push(SpriteVertex {
            position: [world.x, world.y, 0.0],
            uv,
            color,
        });
    }
}

#[cfg(test)]
mod tests {
    use rustforge_core::{Handle, Vec2};

    use super::*;

    #[test]
    fn coalesces_same_texture_sprites_into_single_draw_call() {
        let mut batcher = SpriteBatcher::new();
        let tex_a: TextureHandle = Handle::from_raw(0, 0);
        let tex_b: TextureHandle = Handle::from_raw(1, 0);

        batcher.push(Transform::from_xy(0.0, 0.0), Sprite::new(tex_a, Vec2::splat(32.0)));
        batcher.push(Transform::from_xy(40.0, 0.0), Sprite::new(tex_a, Vec2::splat(32.0)));
        batcher.push(
            Transform::from_xy(80.0, 0.0),
            Sprite::new(tex_b, Vec2::splat(32.0)).with_layer_order(1, 0),
        );

        let stats = batcher.build();
        assert_eq!(stats.sprite_count, 3);
        assert_eq!(stats.draw_calls, 2);
        assert_eq!(stats.vertex_count, 12);
        assert_eq!(stats.index_count, 18);
        assert_eq!(batcher.batches()[0].texture, tex_a);
        assert_eq!(batcher.batches()[0].index_count, 12);
        assert_eq!(batcher.batches()[1].texture, tex_b);
        assert_eq!(batcher.batches()[1].index_count, 6);
    }

    #[test]
    fn sorts_by_sorting_layer_and_z_order() {
        let mut batcher = SpriteBatcher::new();
        let tex_back: TextureHandle = Handle::from_raw(0, 0);
        let tex_mid: TextureHandle = Handle::from_raw(1, 0);
        let tex_front: TextureHandle = Handle::from_raw(2, 0);

        batcher.push(
            Transform::IDENTITY,
            Sprite::new(tex_front, Vec2::splat(16.0)).with_layer_order(2, 0),
        );
        batcher.push(
            Transform::IDENTITY,
            Sprite::new(tex_mid, Vec2::splat(16.0)).with_layer_order(0, 5),
        );
        batcher.push(
            Transform::IDENTITY,
            Sprite::new(tex_back, Vec2::splat(16.0)).with_layer_order(0, -1),
        );

        let stats = batcher.build();
        assert_eq!(stats.draw_calls, 3);
        assert_eq!(batcher.batches()[0].texture, tex_back);
        assert_eq!(batcher.batches()[1].texture, tex_mid);
        assert_eq!(batcher.batches()[2].texture, tex_front);
    }
}
