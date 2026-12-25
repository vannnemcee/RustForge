//! `wgpu` 2D batched sprite renderer supporting alpha blending, sprite sheets,
//! `Camera2D`, and dynamic 2D point lighting.

use std::path::Path;

use bytemuck::{Pod, Zeroable};
use rustforge_assets::ImageData;
use rustforge_core::{ResourcePool, Transform};
use rustforge_renderer::wgpu;
use tracing::debug;

use crate::batch::{BatchStats, SpriteBatcher, SpriteVertex};
use crate::camera::Camera2D;
use crate::error::Renderer2DResult;
use crate::lighting::{Lighting2D, MAX_LIGHTS_2D};
use crate::sprite::Sprite;
use crate::texture::{Texture2D, TextureFilter, TextureHandle};

const SPRITE_2D_SHADER_SOURCE: &str = include_str!("../../../assets/shaders/sprite_2d.wgsl");

const INITIAL_SPRITE_CAPACITY: usize = 256;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Camera2DUniform {
    view_proj: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Lighting2DUniform {
    ambient: [f32; 4],
    light_count: [u32; 4],
    light_pos_radius: [[f32; 4]; MAX_LIGHTS_2D],
    light_color_intensity: [[f32; 4]; MAX_LIGHTS_2D],
}

impl Lighting2DUniform {
    fn from_lighting(lighting: &Lighting2D) -> Self {
        let mut light_pos_radius = [[0.0; 4]; MAX_LIGHTS_2D];
        let mut light_color_intensity = [[0.0; 4]; MAX_LIGHTS_2D];
        let count = lighting.lights.len().min(MAX_LIGHTS_2D);

        for (i, light) in lighting.lights.iter().take(count).enumerate() {
            light_pos_radius[i] = [light.position.x, light.position.y, light.radius, 0.0];
            light_color_intensity[i] = [
                light.color.r,
                light.color.g,
                light.color.b,
                light.intensity,
            ];
        }

        Self {
            ambient: [
                lighting.ambient_color.r,
                lighting.ambient_color.g,
                lighting.ambient_color.b,
                lighting.ambient_intensity,
            ],
            light_count: [count as u32, 0, 0, 0],
            light_pos_radius,
            light_color_intensity,
        }
    }
}

/// Dedicated 2D GPU renderer built on top of `rustforge-renderer`'s `wgpu` device and queue.
pub struct Renderer2D {
    pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    lighting_buffer: wgpu::Buffer,
    frame_bind_group: wgpu::BindGroup,
    texture_bind_group_layout: wgpu::BindGroupLayout,
    textures: ResourcePool<Texture2D>,
    white_texture: TextureHandle,
    vertex_buffer: wgpu::Buffer,
    vertex_capacity: usize,
    index_buffer: wgpu::Buffer,
    index_capacity: usize,
    lighting: Lighting2D,
    batcher: SpriteBatcher,
    last_stats: BatchStats,
}

impl Renderer2D {
    /// Initializes the 2D sprite render pipeline, camera + 2D lighting uniforms, dynamic
    /// batch buffers, and a built-in `1x1` white texture.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("RustForge 2D Sprite Shader"),
            source: wgpu::ShaderSource::Wgsl(SPRITE_2D_SHADER_SOURCE.into()),
        });

        let frame_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("RustForge 2D Frame BindGroupLayout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });

        let texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("RustForge 2D Texture BindGroupLayout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("RustForge 2D Sprite Pipeline Layout"),
            bind_group_layouts: &[&frame_bind_group_layout, &texture_bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("RustForge 2D Sprite Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[SpriteVertex::buffer_layout()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("RustForge 2D Camera Uniform Buffer"),
            size: std::mem::size_of::<Camera2DUniform>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let lighting_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("RustForge 2D Lighting Uniform Buffer"),
            size: std::mem::size_of::<Lighting2DUniform>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("RustForge 2D Frame BindGroup"),
            layout: &frame_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: lighting_buffer.as_entire_binding(),
                },
            ],
        });

        let vertex_capacity = INITIAL_SPRITE_CAPACITY * 4;
        let index_capacity = INITIAL_SPRITE_CAPACITY * 6;
        let vertex_buffer = create_vertex_buffer(device, vertex_capacity);
        let index_buffer = create_index_buffer(device, index_capacity);

        let mut textures = ResourcePool::new();
        let white_img = ImageData::solid_white();
        let white_gpu = Texture2D::from_image_data(
            device,
            queue,
            &texture_bind_group_layout,
            &white_img,
            TextureFilter::Nearest,
            Some("RustForge 2D Default White Texture"),
        );
        let white_texture = textures.insert(white_gpu);

        debug!(
            format = ?surface_format,
            initial_sprite_capacity = INITIAL_SPRITE_CAPACITY,
            "Initialized Renderer2D sprite & 2D lighting pipeline"
        );

        Self {
            pipeline,
            camera_buffer,
            lighting_buffer,
            frame_bind_group,
            texture_bind_group_layout,
            textures,
            white_texture,
            vertex_buffer,
            vertex_capacity,
            index_buffer,
            index_capacity,
            lighting: Lighting2D::unlit(),
            batcher: SpriteBatcher::new(),
            last_stats: BatchStats::default(),
        }
    }

    /// Updates the active 2D ambient and point lighting state for subsequent frames.
    pub fn set_lighting(&mut self, lighting: Lighting2D) {
        self.lighting = lighting;
    }

    /// Returns a reference to the current [`Lighting2D`] configuration.
    #[must_use]
    pub fn lighting(&self) -> &Lighting2D {
        &self.lighting
    }

    /// Uploads CPU [`ImageData`] to the GPU and registers it in the 2D texture pool.
    pub fn create_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &ImageData,
        filter: TextureFilter,
        label: Option<&str>,
    ) -> TextureHandle {
        let texture = Texture2D::from_image_data(
            device,
            queue,
            &self.texture_bind_group_layout,
            image,
            filter,
            label,
        );
        self.textures.insert(texture)
    }

    /// Loads a PNG or JPG image from disk and uploads it as a GPU [`Texture2D`].
    ///
    /// # Errors
    ///
    /// Returns [`crate::Renderer2DError::Asset`] if reading or decoding the file fails.
    pub fn load_texture_from_file(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        path: impl AsRef<Path>,
        filter: TextureFilter,
    ) -> Renderer2DResult<TextureHandle> {
        let path_ref = path.as_ref();
        let image = ImageData::load_from_file(path_ref)?;
        let label = path_ref.to_string_lossy();
        Ok(self.create_texture(device, queue, &image, filter, Some(label.as_ref())))
    }

    /// Returns the built-in `1x1` white texture handle for solid-colored quads.
    #[must_use]
    pub const fn white_texture(&self) -> TextureHandle {
        self.white_texture
    }

    /// Looks up metadata for a registered [`Texture2D`] by handle.
    #[must_use]
    pub fn get_texture(&self, handle: TextureHandle) -> Option<&Texture2D> {
        self.textures.get(handle)
    }

    /// Clears queued sprites in preparation for a new frame.
    pub fn begin_frame(&mut self) {
        self.batcher.clear();
    }

    /// Queues a sprite to be sorted, batched, and rendered this frame.
    pub fn draw_sprite(&mut self, transform: Transform, sprite: Sprite) {
        self.batcher.push(transform, sprite);
    }

    /// Uploads camera matrices, 2D lighting uniforms, and batched sprite vertex/index data.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &Camera2D,
    ) -> BatchStats {
        let camera_uniform = Camera2DUniform {
            view_proj: camera.view_projection_matrix().to_cols_array_2d(),
        };
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&camera_uniform));

        let lighting_uniform = Lighting2DUniform::from_lighting(&self.lighting);
        queue.write_buffer(
            &self.lighting_buffer,
            0,
            bytemuck::bytes_of(&lighting_uniform),
        );

        let stats = self.batcher.build();
        self.last_stats = stats;

        if stats.vertex_count == 0 {
            return stats;
        }

        if stats.vertex_count > self.vertex_capacity {
            self.vertex_capacity = stats.vertex_count.next_power_of_two();
            self.vertex_buffer = create_vertex_buffer(device, self.vertex_capacity);
        }
        if stats.index_count > self.index_capacity {
            self.index_capacity = stats.index_count.next_power_of_two();
            self.index_buffer = create_index_buffer(device, self.index_capacity);
        }

        queue.write_buffer(
            &self.vertex_buffer,
            0,
            bytemuck::cast_slice(self.batcher.vertices()),
        );
        queue.write_buffer(
            &self.index_buffer,
            0,
            bytemuck::cast_slice(self.batcher.indices()),
        );

        stats
    }

    /// Records GPU draw commands for all prepared 2D sprite batches into `render_pass`.
    pub fn render(&self, render_pass: &mut wgpu::RenderPass<'_>) {
        if self.batcher.batches().is_empty() {
            return;
        }

        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &self.frame_bind_group, &[]);
        render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        render_pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        for batch in self.batcher.batches() {
            let Some(texture) = self.textures.get(batch.texture) else {
                continue;
            };
            render_pass.set_bind_group(1, texture.bind_group(), &[]);
            render_pass.draw_indexed(
                batch.index_offset..(batch.index_offset + batch.index_count),
                0,
                0..1,
            );
        }
    }

    /// Returns batch statistics for the most recently prepared frame.
    #[must_use]
    pub const fn last_stats(&self) -> BatchStats {
        self.last_stats
    }
}

fn create_vertex_buffer(device: &wgpu::Device, vertex_capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("RustForge 2D Sprite Vertex Buffer"),
        size: (vertex_capacity * std::mem::size_of::<SpriteVertex>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_index_buffer(device: &wgpu::Device, index_capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("RustForge 2D Sprite Index Buffer"),
        size: (index_capacity * std::mem::size_of::<u32>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
