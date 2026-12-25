//! GPU 2D texture resource and sampling filter modes.

use rustforge_assets::ImageData;
use rustforge_core::Handle;
use rustforge_renderer::wgpu;

/// Generational handle referencing a GPU-uploaded [`Texture2D`] owned by [`crate::Renderer2D`].
pub type TextureHandle = Handle<Texture2D>;

/// Sampling filter mode for 2D textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextureFilter {
    /// Crisp nearest-neighbor sampling (ideal for pixel art and sprite sheets).
    #[default]
    Nearest,
    /// Smooth bilinear filtering (ideal for high-resolution illustrations and UI).
    Linear,
}

impl TextureFilter {
    const fn to_wgpu(self) -> wgpu::FilterMode {
        match self {
            Self::Nearest => wgpu::FilterMode::Nearest,
            Self::Linear => wgpu::FilterMode::Linear,
        }
    }
}

/// GPU-resident RGBA8 2D texture paired with its sampler and shader bind group.
pub struct Texture2D {
    width: u32,
    height: u32,
    filter: TextureFilter,
    _texture: wgpu::Texture,
    _view: wgpu::TextureView,
    _sampler: wgpu::Sampler,
    bind_group: wgpu::BindGroup,
}

impl Texture2D {
    /// Uploads `image` to a `wgpu::Texture` and builds a bind group matching `bind_group_layout`.
    #[must_use]
    pub fn from_image_data(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bind_group_layout: &wgpu::BindGroupLayout,
        image: &ImageData,
        filter: TextureFilter,
        label: Option<&str>,
    ) -> Self {
        let size = wgpu::Extent3d {
            width: image.width(),
            height: image.height(),
            depth_or_array_layers: 1,
        };

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            image.pixels(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * image.width()),
                rows_per_image: Some(image.height()),
            },
            size,
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let filter_mode = filter.to_wgpu();
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("RustForge 2D Sprite Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: filter_mode,
            min_filter: filter_mode,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("RustForge 2D Sprite Texture BindGroup"),
            layout: bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        Self {
            width: image.width(),
            height: image.height(),
            filter,
            _texture: texture,
            _view: view,
            _sampler: sampler,
            bind_group,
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

    /// Returns the sampling filter mode used by this texture.
    #[must_use]
    pub const fn filter(&self) -> TextureFilter {
        self.filter
    }

    /// Returns the `wgpu::BindGroup` bound at `@group(1)` during sprite rendering.
    #[must_use]
    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }
}
