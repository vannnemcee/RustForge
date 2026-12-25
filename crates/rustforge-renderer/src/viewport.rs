//! Offscreen GPU color render target for embedding live 2D and 3D scene viewports
//! inside the native visual editor (`egui-wgpu`).

use crate::color::ClearColor;

/// Owns an offscreen color [`wgpu::Texture`] and [`wgpu::TextureView`] that can be
/// rendered to by 2D or 3D pipelines and then sampled as an editor UI texture.
pub struct ViewportTarget {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
}

impl ViewportTarget {
    /// Creates a new offscreen viewport render target with dimensions clamped to at least `1x1`.
    #[must_use]
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> Self {
        let (width, height) = Self::clamp_dimensions(width, height);
        let (texture, view) = Self::allocate(device, format, width, height);
        Self {
            texture,
            view,
            format,
            width,
            height,
        }
    }

    /// Clamps requested viewport dimensions to valid non-zero GPU texture bounds (`1..=8192`).
    #[must_use]
    pub const fn clamp_dimensions(width: u32, height: u32) -> (u32, u32) {
        let w = if width == 0 {
            1
        } else if width > 8192 {
            8192
        } else {
            width
        };
        let h = if height == 0 {
            1
        } else if height > 8192 {
            8192
        } else {
            height
        };
        (w, h)
    }

    fn allocate(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("RustForge Offscreen Viewport Texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    /// Resizes the offscreen target when physical dimensions change.
    ///
    /// Returns `true` when the texture was recreated (callers should refresh any bound UI texture ID).
    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) -> bool {
        let (w, h) = Self::clamp_dimensions(width, height);
        if self.width == w && self.height == h {
            return false;
        }
        let (texture, view) = Self::allocate(device, self.format, w, h);
        self.texture = texture;
        self.view = view;
        self.width = w;
        self.height = h;
        true
    }

    /// Records a cleared render pass targeting this offscreen texture (with optional depth buffer).
    pub fn render_pass<F>(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        clear_color: ClearColor,
        depth_view: Option<&wgpu::TextureView>,
        draw_fn: F,
    ) where
        F: FnOnce(&mut wgpu::RenderPass<'_>),
    {
        let depth_stencil_attachment =
            depth_view.map(|dv| wgpu::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            });

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("RustForge Offscreen Viewport Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear_color.to_wgpu()),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        draw_fn(&mut pass);
    }

    /// Returns the underlying offscreen [`wgpu::Texture`].
    #[must_use]
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    /// Returns the [`wgpu::TextureView`] used both as render attachment and UI sampled texture.
    #[must_use]
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// Returns the pixel format of the offscreen color texture.
    #[must_use]
    pub const fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Returns the current dimensions in physical pixels as `(width, height)`.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_zero_and_oversized_viewport_dimensions() {
        assert_eq!(ViewportTarget::clamp_dimensions(0, 0), (1, 1));
        assert_eq!(ViewportTarget::clamp_dimensions(1280, 720), (1280, 720));
        assert_eq!(ViewportTarget::clamp_dimensions(99999, 100), (8192, 100));
    }
}
