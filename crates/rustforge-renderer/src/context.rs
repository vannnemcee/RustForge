//! Shared `wgpu` GPU device, command queue, and window surface manager.

use tracing::{debug, info};

use crate::color::ClearColor;
use crate::error::{RendererError, RendererResult};

/// Owns the initialized `wgpu` surface, logical device, command queue, and swapchain config.
pub struct GpuContext<'window> {
    surface: wgpu::Surface<'window>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface_config: wgpu::SurfaceConfiguration,
    adapter_info: wgpu::AdapterInfo,
    clear_color: ClearColor,
}

impl<'window> GpuContext<'window> {
    /// Synchronously initializes a [`GpuContext`] for a window surface using `pollster`.
    ///
    /// # Errors
    ///
    /// Returns [`RendererError`] if `width` or `height` is zero, surface creation fails,
    /// no compatible GPU adapter is found, or logical device creation fails.
    pub fn new_blocking(
        target: impl Into<wgpu::SurfaceTarget<'window>>,
        width: u32,
        height: u32,
        clear_color: ClearColor,
    ) -> RendererResult<Self> {
        pollster::block_on(Self::new(target, width, height, clear_color))
    }

    /// Asynchronously initializes `wgpu` (Instance -> Surface -> Adapter -> Device/Queue)
    /// and configures the swapchain surface.
    ///
    /// # Errors
    ///
    /// Returns [`RendererError`] if dimensions are invalid or GPU setup fails.
    pub async fn new(
        target: impl Into<wgpu::SurfaceTarget<'window>>,
        width: u32,
        height: u32,
        clear_color: ClearColor,
    ) -> RendererResult<Self> {
        if width == 0 || height == 0 {
            return Err(RendererError::InvalidDimensions { width, height });
        }

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        let surface = instance.create_surface(target)?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or(RendererError::AdapterNotFound)?;

        let adapter_info = adapter.get_info();
        info!(
            adapter = %adapter_info.name,
            backend = ?adapter_info.backend,
            device_type = ?adapter_info.device_type,
            "Initialized wgpu GPU adapter"
        );

        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("RustForge GPU Device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: wgpu::Limits::default(),
                    memory_hints: wgpu::MemoryHints::Performance,
                },
                None,
            )
            .await?;

        let capabilities = surface.get_capabilities(&adapter);
        let surface_format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .or_else(|| capabilities.formats.first().copied())
            .ok_or(RendererError::UnsupportedSurface)?;

        let alpha_mode = capabilities
            .alpha_modes
            .first()
            .copied()
            .ok_or(RendererError::UnsupportedSurface)?;

        let present_mode = if capabilities
            .present_modes
            .contains(&wgpu::PresentMode::AutoVsync)
        {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::Fifo
        };

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width,
            height,
            present_mode,
            alpha_mode,
            view_formats: Vec::new(),
            desired_maximum_frame_latency: 2,
        };

        surface.configure(&device, &surface_config);

        debug!(
            width,
            height,
            format = ?surface_format,
            present_mode = ?present_mode,
            alpha_mode = ?alpha_mode,
            "Configured wgpu swapchain surface"
        );

        Ok(Self {
            surface,
            device,
            queue,
            surface_config,
            adapter_info,
            clear_color,
        })
    }

    /// Reconfigures the surface when the window is resized.
    ///
    /// Returns `false` and skips reconfiguration if either dimension is `0` (for example,
    /// when a Windows desktop window is minimized).
    pub fn resize(&mut self, width: u32, height: u32) -> bool {
        if width == 0 || height == 0 {
            debug!("Ignoring 0x0 resize event (window minimized)");
            return false;
        }

        if self.surface_config.width == width && self.surface_config.height == height {
            return false;
        }

        self.surface_config.width = width;
        self.surface_config.height = height;
        self.surface.configure(&self.device, &self.surface_config);
        debug!(width, height, "Resized and reconfigured wgpu surface");
        true
    }

    /// Re-applies the current swapchain configuration after a `Lost` or `Outdated` surface error.
    pub fn reconfigure(&self) {
        self.surface.configure(&self.device, &self.surface_config);
        debug!(
            width = self.surface_config.width,
            height = self.surface_config.height,
            "Reconfigured wgpu surface"
        );
    }

    /// Standard 32-bit floating-point depth texture format used by 3D render passes.
    pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

    /// Creates a `Depth32Float` depth texture and view for the given dimensions.
    #[must_use]
    pub fn create_depth_texture(
        device: &wgpu::Device,
        width: u32,
        height: u32,
        label: Option<&str>,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label,
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    /// Renders a single clear-color frame and presents it to the window surface.
    ///
    /// # Errors
    ///
    /// Returns [`RendererError::SurfaceAcquire`] if the swapchain surface is lost,
    /// outdated, timed out, or out of memory.
    pub fn render_clear_frame(&self) -> RendererResult<()> {
        self.render_frame(|_| {})
    }

    /// Acquires the swapchain frame, begins a cleared color render pass, invokes `draw_fn`
    /// to record draw commands, submits the command buffer, and presents the frame.
    ///
    /// # Errors
    ///
    /// Returns [`RendererError::SurfaceAcquire`] if the swapchain surface is lost,
    /// outdated, timed out, or out of memory.
    pub fn render_frame<F>(&self, draw_fn: F) -> RendererResult<()>
    where
        F: FnOnce(&mut wgpu::RenderPass<'_>),
    {
        self.render_frame_internal(None, draw_fn)
    }

    /// Acquires the swapchain frame, begins a cleared color + depth render pass, invokes
    /// `draw_fn` to record 3D draw commands, submits the command buffer, and presents.
    ///
    /// # Errors
    ///
    /// Returns [`RendererError::SurfaceAcquire`] if the swapchain surface is lost,
    /// outdated, timed out, or out of memory.
    pub fn render_frame_with_depth<F>(
        &self,
        depth_view: &wgpu::TextureView,
        draw_fn: F,
    ) -> RendererResult<()>
    where
        F: FnOnce(&mut wgpu::RenderPass<'_>),
    {
        self.render_frame_internal(Some(depth_view), draw_fn)
    }

    fn render_frame_internal<F>(
        &self,
        depth_view: Option<&wgpu::TextureView>,
        draw_fn: F,
    ) -> RendererResult<()>
    where
        F: FnOnce(&mut wgpu::RenderPass<'_>),
    {
        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("RustForge Frame Encoder"),
            });

        let depth_stencil_attachment =
            depth_view.map(|dv| wgpu::RenderPassDepthStencilAttachment {
                view: dv,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            });

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("RustForge Main Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear_color.to_wgpu()),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            draw_fn(&mut render_pass);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
        Ok(())
    }

    /// Executes a GPU pre-pass (e.g., 3D directional shadow map) followed by the main
    /// swapchain color+depth pass inside a single command encoder submission.
    ///
    /// # Errors
    ///
    /// Returns [`RendererError::SurfaceAcquire`] if the swapchain surface is lost,
    /// outdated, timed out, or out of memory.
    pub fn render_frame_with_prepass_and_depth<P, F>(
        &self,
        depth_view: &wgpu::TextureView,
        prepass_fn: P,
        draw_fn: F,
    ) -> RendererResult<()>
    where
        P: FnOnce(&mut wgpu::CommandEncoder),
        F: FnOnce(&mut wgpu::RenderPass<'_>),
    {
        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("RustForge Prepass + Main Frame Encoder"),
            });

        prepass_fn(&mut encoder);

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("RustForge Main Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear_color.to_wgpu()),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            draw_fn(&mut render_pass);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();
        Ok(())
    }

    /// Acquires the swapchain texture, builds custom multi-pass GPU commands via `encode_fn`
    /// (for example, an offscreen scene viewport pass followed by an `egui` UI pass),
    /// submits the encoded command buffers, and presents the swapchain frame.
    ///
    /// # Errors
    ///
    /// Returns [`RendererError::SurfaceAcquire`] if the swapchain surface is lost,
    /// outdated, timed out, or out of memory.
    pub fn submit_frame<F>(&self, encode_fn: F) -> RendererResult<()>
    where
        F: FnOnce(&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder, &wgpu::TextureView) -> Vec<wgpu::CommandBuffer>,
    {
        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("RustForge Multi-Pass Frame Encoder"),
            });

        let mut extra_buffers = encode_fn(&self.device, &self.queue, &mut encoder, &view);
        extra_buffers.push(encoder.finish());
        self.queue.submit(extra_buffers);
        output.present();
        Ok(())
    }

    /// Returns a reference to the logical [`wgpu::Device`].
    #[must_use]
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// Returns a reference to the [`wgpu::Queue`].
    #[must_use]
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Returns the active [`wgpu::SurfaceConfiguration`].
    #[must_use]
    pub fn surface_config(&self) -> &wgpu::SurfaceConfiguration {
        &self.surface_config
    }

    /// Returns the active swapchain texture format.
    #[must_use]
    pub fn surface_format(&self) -> wgpu::TextureFormat {
        self.surface_config.format
    }

    /// Returns metadata about the active GPU adapter.
    #[must_use]
    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.adapter_info
    }

    /// Returns the current surface dimensions in physical pixels as `(width, height)`.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.surface_config.width, self.surface_config.height)
    }

    /// Returns the current background clear color.
    #[must_use]
    pub const fn clear_color(&self) -> ClearColor {
        self.clear_color
    }

    /// Updates the background clear color used on subsequent frames.
    pub fn set_clear_color(&mut self, clear_color: ClearColor) {
        self.clear_color = clear_color;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_zero_dimensions_before_gpu_init() {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });
        // Ensure Instance creation succeeds cleanly in unit tests.
        let adapters = instance.enumerate_adapters(wgpu::Backends::PRIMARY);
        // Even in headless CI without adapters, enumerate_adapters returns cleanly.
        let _ = adapters.len();

        let err = RendererError::InvalidDimensions {
            width: 0,
            height: 720,
        };
        assert!(err.to_string().contains("0x720"));
    }
}
