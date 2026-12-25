//! Dedicated 3D `wgpu` Cook-Torrance PBR mesh renderer with depth testing, back-face
//! culling, texture mapping, directional/point/spot lighting, and atmospheric skybox.

use std::num::NonZeroU64;

use bytemuck::{Pod, Zeroable};
use rustforge_assets::ImageData;
use rustforge_core::{Mat4, ResourcePool, Transform, Vec3};
use rustforge_renderer::{GpuContext, wgpu};
use tracing::debug;

use crate::camera::Camera3D;
use crate::light::SceneLighting;
use crate::material::{Material3D, MaterialHandle};
use crate::mesh::{GpuMesh, MeshData, MeshHandle, MeshVertex};
use crate::texture::{Texture3D, Texture3DHandle};

const MESH_3D_SHADER_SOURCE: &str = include_str!("../../../assets/shaders/mesh_3d.wgsl");
const SHADOW_3D_SHADER_SOURCE: &str = include_str!("../../../assets/shaders/shadow_3d.wgsl");
const SKYBOX_SHADER_SOURCE: &str = include_str!("../../../assets/shaders/skybox.wgsl");

/// Resolution (width & height in texels) of the directional `Depth32Float` shadow map.
pub const SHADOW_MAP_SIZE: u32 = 2048;

const INITIAL_OBJECT_CAPACITY: usize = 64;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Camera3DUniform {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct LightingUniform {
    ambient_color: [f32; 4],
    dir_direction: [f32; 4],
    dir_color: [f32; 4],
    point_position: [f32; 4],
    point_color: [f32; 4],
    spot_position: [f32; 4],
    spot_direction: [f32; 4],
    spot_color: [f32; 4],
    spot_params: [f32; 4],
    light_view_proj: [[f32; 4]; 4],
    shadow_params: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct ObjectUniform {
    model: [[f32; 4]; 4],
    normal_matrix: [[f32; 4]; 4],
    base_color: [f32; 4],
    material_params: [f32; 4],
}

#[derive(Debug, Clone, Copy)]
struct Draw3DCommand {
    transform: Transform,
    mesh: MeshHandle,
    material: MaterialHandle,
}

#[derive(Debug, Clone, Copy)]
struct PreparedDraw3D {
    mesh: MeshHandle,
    texture: Texture3DHandle,
    dynamic_offset: u32,
}

/// Summary metrics for the most recently prepared 3D frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Render3DStats {
    /// Number of 3D mesh instances submitted this frame.
    pub mesh_count: usize,
    /// Number of GPU draw calls issued.
    pub draw_calls: usize,
    /// Total triangles rendered.
    pub triangle_count: usize,
}

/// Dedicated 3D GPU renderer built on top of `rustforge-renderer`'s `wgpu` device and queue.
pub struct Renderer3D {
    mesh_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    skybox_pipeline: wgpu::RenderPipeline,
    skybox_enabled: bool,
    shadows_enabled: bool,
    _depth_texture: wgpu::Texture,
    depth_view: wgpu::TextureView,
    _shadow_texture: wgpu::Texture,
    shadow_view: wgpu::TextureView,
    _shadow_sampler: wgpu::Sampler,
    camera_buffer: wgpu::Buffer,
    lighting_buffer: wgpu::Buffer,
    frame_bind_group: wgpu::BindGroup,
    shadow_frame_bind_group: wgpu::BindGroup,
    object_bind_group_layout: wgpu::BindGroupLayout,
    texture_bind_group_layout: wgpu::BindGroupLayout,
    object_buffer: wgpu::Buffer,
    object_bind_group: wgpu::BindGroup,
    object_stride: usize,
    object_capacity: usize,
    object_staging: Vec<u8>,
    meshes: ResourcePool<GpuMesh>,
    materials: ResourcePool<Material3D>,
    textures: ResourcePool<Texture3D>,
    white_texture: Texture3DHandle,
    commands: Vec<Draw3DCommand>,
    prepared: Vec<PreparedDraw3D>,
    last_stats: Render3DStats,
}

impl Renderer3D {
    /// Initializes the 3D PBR mesh pipeline, directional 2048x2048 PCF shadow pass pipeline,
    /// procedural atmospheric skybox pipeline, depth buffer (`Depth32Float`), dynamic object
    /// uniforms, and default white texture.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        surface_format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let mesh_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("RustForge 3D PBR + PCF Shadow Shader"),
            source: wgpu::ShaderSource::Wgsl(MESH_3D_SHADER_SOURCE.into()),
        });

        let shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("RustForge 3D Shadow Depth Shader"),
            source: wgpu::ShaderSource::Wgsl(SHADOW_3D_SHADER_SOURCE.into()),
        });

        let skybox_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("RustForge 3D Skybox Shader"),
            source: wgpu::ShaderSource::Wgsl(SKYBOX_SHADER_SOURCE.into()),
        });

        let frame_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("RustForge 3D Frame BindGroupLayout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Depth,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                        count: None,
                    },
                ],
            });

        let shadow_frame_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("RustForge 3D Shadow Frame BindGroupLayout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let object_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("RustForge 3D Object BindGroupLayout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(
                            std::mem::size_of::<ObjectUniform>() as u64,
                        ),
                    },
                    count: None,
                }],
            });

        let texture_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("RustForge 3D Texture BindGroupLayout"),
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

        let mesh_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("RustForge 3D Mesh Pipeline Layout"),
            bind_group_layouts: &[
                &frame_bind_group_layout,
                &object_bind_group_layout,
                &texture_bind_group_layout,
            ],
            push_constant_ranges: &[],
        });

        let mesh_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("RustForge 3D PBR Mesh Pipeline"),
            layout: Some(&mesh_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &mesh_shader,
                entry_point: Some("vs_main"),
                buffers: &[MeshVertex::buffer_layout()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &mesh_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: GpuContext::DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("RustForge 3D Shadow Pipeline Layout"),
                bind_group_layouts: &[&shadow_frame_bind_group_layout, &object_bind_group_layout],
                push_constant_ranges: &[],
            });

        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("RustForge 3D Directional Shadow Pipeline"),
            layout: Some(&shadow_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shadow_shader,
                entry_point: Some("vs_main"),
                buffers: &[MeshVertex::buffer_layout()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: GpuContext::DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let skybox_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("RustForge 3D Skybox Pipeline Layout"),
                bind_group_layouts: &[&frame_bind_group_layout],
                push_constant_ranges: &[],
            });

        let skybox_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("RustForge 3D Skybox Pipeline"),
            layout: Some(&skybox_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &skybox_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &skybox_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: GpuContext::DEPTH_FORMAT,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let (depth_texture, depth_view) = GpuContext::create_depth_texture(
            device,
            width,
            height,
            Some("RustForge 3D Depth Texture"),
        );

        let shadow_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("RustForge 3D Directional Shadow Map"),
            size: wgpu::Extent3d {
                width: SHADOW_MAP_SIZE,
                height: SHADOW_MAP_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: GpuContext::DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shadow_view = shadow_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("RustForge 3D Shadow Comparison Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        let camera_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("RustForge 3D Camera Uniform Buffer"),
            size: std::mem::size_of::<Camera3DUniform>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let lighting_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("RustForge 3D Lighting Uniform Buffer"),
            size: std::mem::size_of::<LightingUniform>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("RustForge 3D Frame BindGroup"),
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
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&shadow_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });

        let shadow_frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("RustForge 3D Shadow Frame BindGroup"),
            layout: &shadow_frame_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 1,
                resource: lighting_buffer.as_entire_binding(),
            }],
        });

        let alignment = device.limits().min_uniform_buffer_offset_alignment as usize;
        let object_stride = align_up(std::mem::size_of::<ObjectUniform>(), alignment);
        let object_capacity = INITIAL_OBJECT_CAPACITY;
        let (object_buffer, object_bind_group) = create_object_uniform_resources(
            device,
            &object_bind_group_layout,
            object_stride,
            object_capacity,
        );

        let mut textures = ResourcePool::new();
        let white_img = ImageData::solid_white();
        let white_gpu = Texture3D::from_image_data(
            device,
            queue,
            &texture_bind_group_layout,
            &white_img,
            Some("RustForge 3D Default White Texture"),
        );
        let white_texture = textures.insert(white_gpu);

        debug!(
            format = ?surface_format,
            width,
            height,
            object_stride,
            "Initialized Renderer3D PBR, Texture Mapping, and Skybox pipelines"
        );

        Self {
            mesh_pipeline,
            shadow_pipeline,
            skybox_pipeline,
            skybox_enabled: true,
            shadows_enabled: true,
            _depth_texture: depth_texture,
            depth_view,
            _shadow_texture: shadow_texture,
            shadow_view,
            _shadow_sampler: shadow_sampler,
            camera_buffer,
            lighting_buffer,
            frame_bind_group,
            shadow_frame_bind_group,
            object_bind_group_layout,
            texture_bind_group_layout,
            object_buffer,
            object_bind_group,
            object_stride,
            object_capacity,
            object_staging: Vec::with_capacity(object_stride * object_capacity),
            meshes: ResourcePool::new(),
            materials: ResourcePool::new(),
            textures,
            white_texture,
            commands: Vec::new(),
            prepared: Vec::new(),
            last_stats: Render3DStats::default(),
        }
    }

    /// Enables or disables the atmospheric skybox pass.
    pub fn set_skybox_enabled(&mut self, enabled: bool) {
        self.skybox_enabled = enabled;
    }

    /// Returns whether the procedural skybox pass is enabled.
    #[must_use]
    pub const fn skybox_enabled(&self) -> bool {
        self.skybox_enabled
    }

    /// Enables or disables real-time directional PCF shadow mapping.
    pub fn set_shadows_enabled(&mut self, enabled: bool) {
        self.shadows_enabled = enabled;
    }

    /// Returns whether real-time directional PCF shadow mapping is enabled.
    #[must_use]
    pub const fn shadows_enabled(&self) -> bool {
        self.shadows_enabled
    }

    /// Recreates the 3D depth texture when the viewport size changes.
    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let (depth_texture, depth_view) = GpuContext::create_depth_texture(
            device,
            width,
            height,
            Some("RustForge 3D Depth Texture"),
        );
        self._depth_texture = depth_texture;
        self.depth_view = depth_view;
        debug!(width, height, "Resized Renderer3D depth buffer");
    }

    /// Returns the `Depth32Float` attachment view for [`GpuContext::render_frame_with_depth`].
    #[must_use]
    pub fn depth_view(&self) -> &wgpu::TextureView {
        &self.depth_view
    }

    /// Uploads a [`MeshData`] to the GPU and returns its generational [`MeshHandle`].
    pub fn create_mesh(
        &mut self,
        device: &wgpu::Device,
        data: &MeshData,
        label: Option<&str>,
    ) -> MeshHandle {
        let gpu_mesh = GpuMesh::from_mesh_data(device, data, label);
        self.meshes.insert(gpu_mesh)
    }

    /// Uploads an [`ImageData`] as a GPU [`Texture3D`] albedo map.
    pub fn create_texture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &ImageData,
        label: Option<&str>,
    ) -> Texture3DHandle {
        let tex = Texture3D::from_image_data(
            device,
            queue,
            &self.texture_bind_group_layout,
            image,
            label,
        );
        self.textures.insert(tex)
    }

    /// Registers a [`Material3D`] and returns its generational [`MaterialHandle`].
    pub fn create_material(&mut self, material: Material3D) -> MaterialHandle {
        self.materials.insert(material)
    }

    /// Returns a mutable reference to an existing [`Material3D`] for live editing.
    #[must_use]
    pub fn get_material_mut(&mut self, handle: MaterialHandle) -> Option<&mut Material3D> {
        self.materials.get_mut(handle)
    }

    /// Updates an existing [`Material3D`] in-place without allocating a new slot.
    ///
    /// Returns `true` if `handle` was live and updated, or `false` if stale.
    pub fn update_material(&mut self, handle: MaterialHandle, material: Material3D) -> bool {
        if let Some(existing) = self.materials.get_mut(handle) {
            *existing = material;
            true
        } else {
            false
        }
    }

    /// Returns the number of live GPU meshes registered in this renderer.
    #[must_use]
    pub fn mesh_count(&self) -> usize {
        self.meshes.len()
    }

    /// Returns the number of live materials registered in this renderer.
    #[must_use]
    pub fn material_count(&self) -> usize {
        self.materials.len()
    }

    /// Returns the number of live 3D GPU textures registered in this renderer.
    #[must_use]
    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }

    /// Clears queued 3D draw commands in preparation for a new frame.
    pub fn begin_frame(&mut self) {
        self.commands.clear();
        self.prepared.clear();
    }

    /// Queues a 3D mesh instance to be rendered with `transform` and `material`.
    pub fn draw_mesh(&mut self, transform: Transform, mesh: MeshHandle, material: MaterialHandle) {
        self.commands.push(Draw3DCommand {
            transform,
            mesh,
            material,
        });
    }

    /// Uploads camera, multi-light, and per-object PBR transform/material uniforms to the GPU.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera: &Camera3D,
        lighting: &SceneLighting,
    ) -> Render3DStats {
        let cam_pos = camera.position();
        let vp = camera.view_projection_matrix();
        let camera_uniform = Camera3DUniform {
            view_proj: vp.to_cols_array_2d(),
            inv_view_proj: vp.inverse().to_cols_array_2d(),
            camera_pos: [cam_pos.x, cam_pos.y, cam_pos.z, 1.0],
        };
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&camera_uniform));

        let dir_vec = lighting.directional.direction.normalize_or_zero();
        let spot_dir = lighting.spot.direction.normalize_or_zero();
        let light_vp = compute_directional_light_matrix(dir_vec, camera.target);
        let lighting_uniform = LightingUniform {
            ambient_color: [
                lighting.ambient_color.r,
                lighting.ambient_color.g,
                lighting.ambient_color.b,
                lighting.ambient_intensity,
            ],
            dir_direction: [dir_vec.x, dir_vec.y, dir_vec.z, 0.0],
            dir_color: [
                lighting.directional.color.r,
                lighting.directional.color.g,
                lighting.directional.color.b,
                lighting.directional.intensity,
            ],
            point_position: [
                lighting.point.position.x,
                lighting.point.position.y,
                lighting.point.position.z,
                lighting.point.range,
            ],
            point_color: [
                lighting.point.color.r,
                lighting.point.color.g,
                lighting.point.color.b,
                lighting.point.intensity,
            ],
            spot_position: [
                lighting.spot.position.x,
                lighting.spot.position.y,
                lighting.spot.position.z,
                lighting.spot.range,
            ],
            spot_direction: [
                spot_dir.x,
                spot_dir.y,
                spot_dir.z,
                lighting.spot.outer_angle_radians.cos(),
            ],
            spot_color: [
                lighting.spot.color.r,
                lighting.spot.color.g,
                lighting.spot.color.b,
                lighting.spot.intensity,
            ],
            spot_params: [lighting.spot.inner_angle_radians.cos(), 0.0, 0.0, 0.0],
            light_view_proj: light_vp.to_cols_array_2d(),
            shadow_params: [
                if self.shadows_enabled { 1.0 } else { 0.0 },
                0.0022,
                1.0 / SHADOW_MAP_SIZE as f32,
                0.72,
            ],
        };
        queue.write_buffer(
            &self.lighting_buffer,
            0,
            bytemuck::bytes_of(&lighting_uniform),
        );

        self.prepared.clear();
        if self.commands.is_empty() {
            self.last_stats = Render3DStats::default();
            return self.last_stats;
        }

        if self.commands.len() > self.object_capacity {
            self.object_capacity = self.commands.len().next_power_of_two();
            let (buffer, bind_group) = create_object_uniform_resources(
                device,
                &self.object_bind_group_layout,
                self.object_stride,
                self.object_capacity,
            );
            self.object_buffer = buffer;
            self.object_bind_group = bind_group;
        }

        self.object_staging.clear();
        self.object_staging
            .resize(self.commands.len() * self.object_stride, 0);

        let mut triangle_count = 0usize;
        for cmd in &self.commands {
            let Some(gpu_mesh) = self.meshes.get(cmd.mesh) else {
                continue;
            };
            let material = self
                .materials
                .get(cmd.material)
                .copied()
                .unwrap_or_default();

            let slot_index = self.prepared.len();
            let byte_offset = slot_index * self.object_stride;

            let model = cmd.transform.to_mat4();
            let normal_matrix = model.inverse().transpose();
            let uniform = ObjectUniform {
                model: model.to_cols_array_2d(),
                normal_matrix: normal_matrix.to_cols_array_2d(),
                base_color: material.base_color.to_array(),
                material_params: [
                    material.roughness,
                    material.metallic,
                    material.ambient_strength,
                    0.0,
                ],
            };

            let bytes = bytemuck::bytes_of(&uniform);
            self.object_staging[byte_offset..byte_offset + bytes.len()].copy_from_slice(bytes);

            triangle_count += (gpu_mesh.index_count() / 3) as usize;
            self.prepared.push(PreparedDraw3D {
                mesh: cmd.mesh,
                texture: material.albedo_texture.unwrap_or(self.white_texture),
                dynamic_offset: u32::try_from(byte_offset)
                    .expect("3D dynamic uniform offset exceeded u32"),
            });
        }

        if !self.prepared.is_empty() {
            let used_bytes = self.prepared.len() * self.object_stride;
            queue.write_buffer(&self.object_buffer, 0, &self.object_staging[..used_bytes]);
        }

        self.last_stats = Render3DStats {
            mesh_count: self.prepared.len(),
            draw_calls: self.prepared.len() + usize::from(self.skybox_enabled),
            triangle_count,
        };
        self.last_stats
    }

    /// Records the directional light depth-only shadow map pass onto `encoder`.
    ///
    /// Call this once per frame after [`Self::prepare`] and before [`Self::render`] so
    /// `mesh_3d.wgsl` samples up-to-date 2048x2048 PCF soft shadows.
    pub fn render_shadow_pass(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut shadow_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("RustForge 3D Directional Shadow Pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.shadow_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        if !self.shadows_enabled || self.prepared.is_empty() {
            return;
        }

        shadow_pass.set_pipeline(&self.shadow_pipeline);
        shadow_pass.set_bind_group(0, &self.shadow_frame_bind_group, &[]);
        for item in &self.prepared {
            let Some(gpu_mesh) = self.meshes.get(item.mesh) else {
                continue;
            };
            shadow_pass.set_bind_group(1, &self.object_bind_group, &[item.dynamic_offset]);
            shadow_pass.set_vertex_buffer(0, gpu_mesh.vertex_buffer().slice(..));
            shadow_pass.set_index_buffer(
                gpu_mesh.index_buffer().slice(..),
                wgpu::IndexFormat::Uint32,
            );
            shadow_pass.draw_indexed(0..gpu_mesh.index_count(), 0, 0..1);
        }
    }

    /// Records GPU draw commands for all prepared 3D mesh instances and the skybox pass.
    pub fn render(&self, render_pass: &mut wgpu::RenderPass<'_>) {
        if !self.prepared.is_empty() {
            render_pass.set_pipeline(&self.mesh_pipeline);
            render_pass.set_bind_group(0, &self.frame_bind_group, &[]);

            for item in &self.prepared {
                let Some(gpu_mesh) = self.meshes.get(item.mesh) else {
                    continue;
                };
                let tex = self
                    .textures
                    .get(item.texture)
                    .or_else(|| self.textures.get(self.white_texture));
                let Some(tex) = tex else {
                    continue;
                };
                render_pass.set_bind_group(1, &self.object_bind_group, &[item.dynamic_offset]);
                render_pass.set_bind_group(2, tex.bind_group(), &[]);
                render_pass.set_vertex_buffer(0, gpu_mesh.vertex_buffer().slice(..));
                render_pass.set_index_buffer(
                    gpu_mesh.index_buffer().slice(..),
                    wgpu::IndexFormat::Uint32,
                );
                render_pass.draw_indexed(0..gpu_mesh.index_count(), 0, 0..1);
            }
        }

        // Draw procedural skybox last at depth z = 1.0 (LessEqual) so occluded pixels are skipped.
        if self.skybox_enabled {
            render_pass.set_pipeline(&self.skybox_pipeline);
            render_pass.set_bind_group(0, &self.frame_bind_group, &[]);
            render_pass.draw(0..3, 0..1);
        }
    }

    /// Returns render statistics for the most recently prepared 3D frame.
    #[must_use]
    pub const fn last_stats(&self) -> Render3DStats {
        self.last_stats
    }
}

/// Computes a stable right-handed orthographic view-projection matrix (`z` in `0..=1`)
/// centered on `focus` along the normalized directional light travel direction `light_dir`.
#[must_use]
pub fn compute_directional_light_matrix(light_dir: Vec3, focus: Vec3) -> Mat4 {
    let dir = if light_dir.length_squared() > 1e-6 {
        light_dir.normalize()
    } else {
        Vec3::new(-0.45, -0.82, -0.36).normalize()
    };
    let light_pos = focus - dir * 18.0;
    let up = if dir.y.abs() > 0.96 { Vec3::Z } else { Vec3::Y };
    let view = Mat4::look_at_rh(light_pos, focus, up);
    let proj = Mat4::orthographic_rh(-12.0, 12.0, -12.0, 12.0, 0.5, 42.0);
    proj * view
}

fn align_up(value: usize, alignment: usize) -> usize {
    let align = alignment.max(1);
    value.div_ceil(align) * align
}

fn create_object_uniform_resources(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    stride: usize,
    capacity: usize,
) -> (wgpu::Buffer, wgpu::BindGroup) {
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("RustForge 3D Dynamic Object Uniform Buffer"),
        size: (stride * capacity) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("RustForge 3D Object BindGroup"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &buffer,
                offset: 0,
                size: NonZeroU64::new(std::mem::size_of::<ObjectUniform>() as u64),
            }),
        }],
    });

    (buffer, bind_group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligns_object_uniform_stride_to_gpu_requirement() {
        assert_eq!(std::mem::size_of::<Camera3DUniform>(), 144);
        assert_eq!(std::mem::size_of::<LightingUniform>(), 224);
        assert_eq!(std::mem::size_of::<ObjectUniform>(), 160);
        assert_eq!(align_up(160, 256), 256);
    }

    #[test]
    fn directional_light_matrix_projects_focus_into_valid_shadow_ndc() {
        let light_dir = Vec3::new(-0.45, -0.82, -0.36).normalize();
        let focus = Vec3::new(0.0, 0.5, 0.0);
        let vp = compute_directional_light_matrix(light_dir, focus);
        let clip = vp * focus.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() < 0.01 && ndc.y.abs() < 0.01);
        assert!((0.0..=1.0).contains(&ndc.z), "shadow NDC z must be in 0..=1, got {}", ndc.z);
    }
}
