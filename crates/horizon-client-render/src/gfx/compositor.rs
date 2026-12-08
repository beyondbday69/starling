//! Splitscreen: several players' renderers draw offscreen on one device, and the
//! compositor copies each frame into its place on a window's surface. A window holds views but
//! never owns them, so a view can later move to another window (another monitor, detached).
use super::Renderer;
use crate::Result;
use std::sync::Arc;
use winit::window::Window;

pub struct Compositor {
    surface: horizon_vk::Surface<'static>,
    device: horizon_vk::Device,
    queue: horizon_vk::Queue,
    config: horizon_vk::SurfaceConfiguration,
    present_modes: Vec<horizon_vk::PresentMode>,
    suspended: bool,
}

impl Renderer {
    /// A compositor for `window` on this renderer's device, presenting on the surface it gave up.
    pub fn compositor(&self, window: Arc<Window>) -> Result<Compositor> {
        // The surface this renderer set aside for its successor (`release_surface`), else a new
        // one: a window can't keep two.
        let spare = self
            .spare_surface
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        let surface = match spare {
            Some(surface) => surface,
            None => self.instance.create_surface(window.clone())?,
        };
        Compositor::new(
            surface,
            &self.adapter,
            &self.device,
            &self.queue,
            window.inner_size().into(),
        )
    }

    /// The last offscreen frame (`--offscreen`), for the compositor.
    pub fn offscreen_frame(&self) -> Option<&horizon_vk::Texture> {
        self.offscreen.as_ref()
    }

    /// Splitscreen turned off: a compositor's surface, set aside for the renderer that draws on
    /// the window again (it takes it, as after `release_surface`).
    pub fn take_back(&self, compositor: Compositor) {
        *self
            .spare_surface
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(compositor.surface);
    }
}

impl Compositor {
    /// Present offscreen BGRA frames on a compatible surface using their existing device.
    /// The surface must support COPY_DST and Bgra8Unorm; unsupported surfaces return an error.
    pub fn new(
        surface: horizon_vk::Surface<'static>,
        adapter: &horizon_vk::Adapter,
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        size: [u32; 2],
    ) -> Result<Self> {
        let caps = surface.get_capabilities(adapter);
        // ponytail: a plain texture copy needs the offscreen frames' format; a blit pass would
        // take any surface format (Rgba8Unorm on some Linux drivers).
        if !caps.usages.contains(horizon_vk::TextureUsages::COPY_DST) {
            return Err("surface does not support copying offscreen frames".into());
        }
        let format = horizon_vk::TextureFormat::Bgra8Unorm;
        if !caps.formats.contains(&format) {
            return Err(format!(
                "splitscreen needs a {format:?} surface; this one offers {:?}",
                caps.formats
            )
            .into());
        }
        let max = device.limits().max_texture_dimension_2d;
        let config = horizon_vk::SurfaceConfiguration {
            usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT
                | horizon_vk::TextureUsages::COPY_DST,
            format,
            width: size[0].clamp(1, max),
            height: size[1].clamp(1, max),
            present_mode: horizon_vk::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: horizon_vk::CompositeAlphaMode::Opaque,
            view_formats: vec![],
            color_space: horizon_vk::SurfaceColorSpace::default(),
        };
        surface.configure(device, &config);
        Ok(Compositor {
            surface,
            device: device.clone(),
            queue: queue.clone(),
            config,
            present_modes: caps.present_modes,
            suspended: !super::drawable_size(size[0], size[1], max),
        })
    }

    /// Vsync on: presents wait for the display. Off: they don't (Mailbox, else Immediate).
    pub fn set_vsync(&mut self, vsync: bool) {
        let mode = [
            horizon_vk::PresentMode::Mailbox,
            horizon_vk::PresentMode::Immediate,
        ]
        .into_iter()
        .find(|m| !vsync && self.present_modes.contains(m))
        .unwrap_or(horizon_vk::PresentMode::Fifo);
        if mode != self.config.present_mode {
            self.config.present_mode = mode;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.suspended =
            !super::drawable_size(width, height, self.device.limits().max_texture_dimension_2d);
        if !self.suspended {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// Copy each view's frame to its top-left corner on the window and present. Frames that
    /// don't fit are clipped; parts of the window no view covers (a view before its first frame,
    /// one still at its old size after a resize) are black. Nothing when the window has no frame
    /// to give (occluded, resized, timed out). Returns true when a frame was submitted.
    pub fn present(&mut self, views: &[(&horizon_vk::Texture, [u32; 2])]) -> bool {
        if self.suspended {
            return false;
        }
        let frame = match self.surface.get_current_texture() {
            horizon_vk::CurrentSurfaceTexture::Success(f)
            | horizon_vk::CurrentSurfaceTexture::Suboptimal(f) => f,
            horizon_vk::CurrentSurfaceTexture::Outdated
            | horizon_vk::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
            _ => return false,
        };
        let mut encoder =
            self.device
                .create_command_encoder(&horizon_vk::CommandEncoderDescriptor {
                    label: Some("Splitscreen compositor"),
                });
        let target = frame.texture.create_view(&Default::default());
        drop(
            encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
                label: Some("Splitscreen compositor clear"),
                color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: horizon_vk::Operations {
                        load: horizon_vk::LoadOp::Clear(horizon_vk::Color::BLACK),
                        store: horizon_vk::StoreOp::Store,
                    },
                })],
                ..Default::default()
            }),
        );
        for &(texture, [x, y]) in views {
            let [width, height] = clipped_size(
                [texture.width(), texture.height()],
                [x, y],
                [self.config.width, self.config.height],
            );
            if width == 0 || height == 0 {
                continue;
            }
            encoder.copy_texture_to_texture(
                texture.as_image_copy(),
                horizon_vk::TexelCopyTextureInfo {
                    origin: horizon_vk::Origin3d { x, y, z: 0 },
                    ..frame.texture.as_image_copy()
                },
                horizon_vk::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        true
    }
}

/// Copies never reach past the surface, including while a resized view still has its old frame.
fn clipped_size(view: [u32; 2], at: [u32; 2], surface: [u32; 2]) -> [u32; 2] {
    [
        view[0].min(surface[0].saturating_sub(at[0])),
        view[1].min(surface[1].saturating_sub(at[1])),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_clipped_to_the_window_during_resize() {
        assert_eq!(clipped_size([640, 480], [0, 0], [1280, 720]), [640, 480]);
        assert_eq!(
            clipped_size([640, 480], [1000, 600], [1280, 720]),
            [280, 120]
        );
        assert_eq!(clipped_size([640, 480], [1280, 720], [1280, 720]), [0, 0]);
        assert_eq!(
            clipped_size([640, 480], [u32::MAX, 0], [1280, 720]),
            [0, 480]
        );
    }
}
