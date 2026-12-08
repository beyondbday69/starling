//! Vanilla's menu background blur (`GameRenderer.processBlurEffect`, the
//! `minecraft:blur` post chain): three rounds of a horizontal then a vertical
//! `post/box_blur` pass over the frame drawn so far, `menuBackgroundBlurriness`
//! framebuffer pixels wide, before the screen is drawn over it. Works in the
//! frame's own (gamma) values, as vanilla's main target does, and needs a
//! swapchain that can be copied from.
//!
//! On a software adapter (WARP, llvmpipe) the rounds run at half the frame's
//! width and height with half the radius: the same blur, a quarter of the
//! pixels. At full size they took 250 ms of a CPU per frame at 1440x900, and
//! every blurred menu ran at 3 FPS (#5185).
//!
//! Under a paused single-player menu the world does not move: `keep` holds the
//! blurred frame and `draw_kept` puts it back on the next frames, which then
//! draw neither the world nor the blur. Adapted from Vasysik/horizon-android
//! (`MenuBlur::blit_cached`, its commit 77b9e17f76), MIT, copyright (c) 2026
//! Ludovic Marie and the Horizon contributors; see THIRD_PARTY_NOTICES.md.

/// `blur.json`: the passes' directions, ping-ponging between the copied
/// frame and a swap texture; the last one writes the frame.
const PASSES: [[f32; 2]; 6] = [
    [1.0, 0.0],
    [0.0, 1.0],
    [1.0, 0.0],
    [0.0, 1.0],
    [1.0, 0.0],
    [0.0, 1.0],
];

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    size_dir: [f32; 4],
    radius: [f32; 4],
}

pub struct MenuBlur {
    layout: horizon_vk::BindGroupLayout,
    pipeline: horizon_vk::RenderPipeline,
    sampler: horizon_vk::Sampler,
    /// One per pass, then the half-size copy's.
    uniforms: Vec<horizon_vk::Buffer>,
    /// The copied frame (`minecraft:main`) and `swap`; at half size, then the
    /// frame copied at full size.
    targets: Vec<(horizon_vk::Texture, horizon_vk::TextureView)>,
    size: [u32; 2],
    format: horizon_vk::TextureFormat,
    /// Blur at half size (`new`'s `software`).
    half: bool,
    /// The frame size and radius of the blurred frame `keep` holds.
    kept: Option<([u32; 2], f32)>,
}
impl MenuBlur {
    /// `format` is the swapchain's; the blur works in its non-sRGB view. `software`:
    /// the adapter renders on the CPU, so the blur runs at half size.
    pub fn new(
        device: &horizon_vk::Device,
        format: horizon_vk::TextureFormat,
        software: bool,
    ) -> Self {
        let format = format.remove_srgb_suffix();
        let shader = device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
            label: Some("Menu blur"),
            source: horizon_vk::ShaderSource::Wgsl(include_str!("menu_blur.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
            label: Some("Menu blur bindings"),
            entries: &[
                horizon_vk::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: horizon_vk::ShaderStages::FRAGMENT,
                    ty: horizon_vk::BindingType::Texture {
                        sample_type: horizon_vk::TextureSampleType::Float { filterable: true },
                        view_dimension: horizon_vk::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                horizon_vk::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: horizon_vk::ShaderStages::FRAGMENT,
                    ty: horizon_vk::BindingType::Sampler(horizon_vk::SamplerBindingType::Filtering),
                    count: None,
                },
                horizon_vk::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: horizon_vk::ShaderStages::FRAGMENT,
                    ty: horizon_vk::BindingType::Buffer {
                        ty: horizon_vk::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout =
            device.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
                label: Some("Menu blur"),
                bind_group_layouts: &[Some(&layout)],
                ..Default::default()
            });
        let pipeline = device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
            label: Some("Menu blur pass"),
            layout: Some(&pipeline_layout),
            vertex: horizon_vk::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(horizon_vk::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(horizon_vk::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: horizon_vk::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        // The post chain's "bilinear": true inputs, clamped like render targets.
        let sampler = device.create_sampler(&horizon_vk::SamplerDescriptor {
            label: Some("Menu blur"),
            mag_filter: horizon_vk::FilterMode::Linear,
            min_filter: horizon_vk::FilterMode::Linear,
            address_mode_u: horizon_vk::AddressMode::ClampToEdge,
            address_mode_v: horizon_vk::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let uniforms = (0..=PASSES.len())
            .map(|_| {
                device.create_buffer(&horizon_vk::BufferDescriptor {
                    label: Some("Menu blur pass"),
                    size: std::mem::size_of::<Uniform>() as u64,
                    usage: horizon_vk::BufferUsages::UNIFORM | horizon_vk::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .collect();
        Self {
            layout,
            pipeline,
            sampler,
            uniforms,
            targets: Vec::new(),
            size: [0, 0],
            format,
            half: software,
            kept: None,
        }
    }
    /// The size the blur's rounds run at for a frame of `size`.
    fn work_size(&self, size: [u32; 2]) -> [u32; 2] {
        if self.half {
            size.map(|s| s.div_ceil(2))
        } else {
            size
        }
    }
    fn ensure(&mut self, device: &horizon_vk::Device, size: [u32; 2]) {
        if self.size == size && !self.targets.is_empty() {
            return;
        }
        self.kept = None;
        self.size = size;
        let work = self.work_size(size);
        let sizes = if self.half {
            vec![work, work, size]
        } else {
            vec![work, work]
        };
        self.targets = sizes
            .into_iter()
            .map(|size| {
                let texture = device.create_texture(&horizon_vk::TextureDescriptor {
                    label: Some("Menu blur target"),
                    size: horizon_vk::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: horizon_vk::TextureDimension::D2,
                    format: self.format,
                    usage: horizon_vk::TextureUsages::TEXTURE_BINDING
                        | horizon_vk::TextureUsages::RENDER_ATTACHMENT
                        | horizon_vk::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let view = texture.create_view(&Default::default());
                (texture, view)
            })
            .collect();
    }
    /// Give the targets' video memory back: no frame blurs until the next
    /// screen that does, which makes them again.
    pub fn release(&mut self) {
        self.targets.clear();
        self.kept = None;
    }
    /// Drop the frame `keep` holds: the next blurred menu blurs the world again.
    pub fn forget(&mut self) {
        self.kept = None;
    }
    /// Whether `keep` holds a frame of `size` blurred by `radius`.
    pub fn kept(&self, size: [u32; 2], radius: f32) -> bool {
        self.kept == Some((size, radius)) && !self.targets.is_empty()
    }
    /// The target `keep` copies into: one of the frame's size that `apply`'s
    /// last pass has already read (the copied frame at half size, else the
    /// first ping-pong target).
    fn kept_target(&self) -> usize {
        if self.half { 2 } else { 0 }
    }
    /// After `apply` blurred `frame` (and what was drawn before it) at `size`
    /// by `radius`: hold a copy of it for `draw_kept`.
    pub fn keep(
        &mut self,
        encoder: &mut horizon_vk::CommandEncoder,
        frame: &horizon_vk::Texture,
        size: [u32; 2],
        radius: f32,
    ) {
        if self.targets.is_empty() || self.size != size {
            return;
        }
        encoder.copy_texture_to_texture(
            frame.as_image_copy(),
            self.targets[self.kept_target()].0.as_image_copy(),
            horizon_vk::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
        );
        self.kept = Some((size, radius));
    }
    /// Draw the frame `keep` holds into `target` (the frame's non-sRGB view):
    /// a radius of 0 samples each pixel at its centre, a plain copy.
    pub fn draw_kept(
        &self,
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        encoder: &mut horizon_vk::CommandEncoder,
        target: &horizon_vk::TextureView,
    ) {
        if self.kept.is_none() || self.targets.is_empty() {
            return;
        }
        let data = Uniform {
            size_dir: [self.size[0] as f32, self.size[1] as f32, 0.0, 0.0],
            radius: [0.0; 4],
        };
        let source = &self.targets[self.kept_target()].1;
        self.pass(device, queue, encoder, 0, data, source, target, None);
    }
    /// Blur `frame` (the swapchain texture) in place through `target`, its
    /// non-sRGB view, by `radius` pixels (`menuBackgroundBlurriness`).
    #[allow(clippy::too_many_arguments)]
    #[horizon_mod_api_macros::replaceable]
    pub fn apply(
        &mut self,
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        encoder: &mut horizon_vk::CommandEncoder,
        frame: &horizon_vk::Texture,
        target: &horizon_vk::TextureView,
        size: [u32; 2],
        radius: f32,
        timing: Option<&mut crate::gfx::pack_timing::PassTiming>,
    ) {
        let copy = self.source(device, size).0;
        encoder.copy_texture_to_texture(
            frame.as_image_copy(),
            copy.as_image_copy(),
            horizon_vk::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
        );
        self.blur(device, queue, encoder, target, size, radius, timing);
    }
    /// The blur's copy of a frame of `size`, for a picture drawn into it rather than copied
    /// (HDR output's composite, `Hdr::composite`), then `blur`.
    pub fn source(
        &mut self,
        device: &horizon_vk::Device,
        size: [u32; 2],
    ) -> (horizon_vk::Texture, horizon_vk::TextureView) {
        self.ensure(device, size);
        self.targets[if self.half { 2 } else { 0 }].clone()
    }
    /// Blur what `source` holds into `target`, as `apply` blurs its copy of the frame.
    #[allow(clippy::too_many_arguments)]
    pub fn blur(
        &mut self,
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        encoder: &mut horizon_vk::CommandEncoder,
        target: &horizon_vk::TextureView,
        size: [u32; 2],
        radius: f32,
        mut timing: Option<&mut crate::gfx::pack_timing::PassTiming>,
    ) {
        self.ensure(device, size);
        let work = self.work_size(size);
        let radius = if self.half { radius / 2.0 } else { radius };
        if self.half {
            // A radius of 0 samples each half-size pixel's 2x2 block at its shared
            // corner: their mean.
            let data = Uniform {
                size_dir: [size[0] as f32, size[1] as f32, 0.0, 0.0],
                radius: [0.0; 4],
            };
            let (source, output) = (&self.targets[2].1, &self.targets[0].1);
            self.pass(
                device,
                queue,
                encoder,
                PASSES.len(),
                data,
                source,
                output,
                None,
            );
        }
        for (i, dir) in PASSES.iter().enumerate() {
            let data = Uniform {
                size_dir: [work[0] as f32, work[1] as f32, dir[0], dir[1]],
                radius: [radius, 0.0, 0.0, 0.0],
            };
            let source = &self.targets[i % 2].1;
            // The last pass writes the frame; from half size it samples up as it blurs.
            let output = if i + 1 == PASSES.len() {
                target
            } else {
                &self.targets[(i + 1) % 2].1
            };
            self.pass(
                device,
                queue,
                encoder,
                i,
                data,
                source,
                output,
                timing.as_deref_mut(),
            );
        }
    }
    /// One `box_blur` pass from `source` into `output` with uniform buffer `slot`.
    #[allow(clippy::too_many_arguments)]
    fn pass(
        &self,
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        encoder: &mut horizon_vk::CommandEncoder,
        slot: usize,
        data: Uniform,
        source: &horizon_vk::TextureView,
        output: &horizon_vk::TextureView,
        timing: Option<&mut crate::gfx::pack_timing::PassTiming>,
    ) {
        queue.write_buffer(&self.uniforms[slot], 0, bytemuck::bytes_of(&data));
        let group = device.create_bind_group(&horizon_vk::BindGroupDescriptor {
            label: Some("Menu blur pass"),
            layout: &self.layout,
            entries: &[
                horizon_vk::BindGroupEntry {
                    binding: 0,
                    resource: horizon_vk::BindingResource::TextureView(source),
                },
                horizon_vk::BindGroupEntry {
                    binding: 1,
                    resource: horizon_vk::BindingResource::Sampler(&self.sampler),
                },
                horizon_vk::BindGroupEntry {
                    binding: 2,
                    resource: self.uniforms[slot].as_entire_binding(),
                },
            ],
        });
        let attachments = [Some(horizon_vk::RenderPassColorAttachment {
            view: output,
            resolve_target: None,
            depth_slice: None,
            ops: horizon_vk::Operations {
                load: horizon_vk::LoadOp::Clear(horizon_vk::Color::BLACK),
                store: horizon_vk::StoreOp::Store,
            },
        })];
        let mut pass = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
            label: Some("Menu blur pass"),
            timestamp_writes: timing.and_then(|t| t.writes("Menu blur")),
            color_attachments: &attachments,
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame of hard stripes, blurred, read back.
    fn blurred(
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        blur: &mut MenuBlur,
        size: [u32; 2],
    ) -> Vec<u8> {
        let format = horizon_vk::TextureFormat::Rgba8Unorm;
        let extent = horizon_vk::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let stripes: Vec<u8> = (0..size[0] * size[1])
            .flat_map(|i| if i % 4 < 2 { [255; 4] } else { [0, 0, 0, 255] })
            .collect();
        let frame = horizon_vk::util::DeviceExt::create_texture_with_data(
            device,
            queue,
            &horizon_vk::TextureDescriptor {
                label: None,
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: horizon_vk::TextureDimension::D2,
                format,
                usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT
                    | horizon_vk::TextureUsages::COPY_SRC
                    | horizon_vk::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            horizon_vk::util::TextureDataOrder::LayerMajor,
            &stripes,
        );
        let out = device.create_buffer(&horizon_vk::BufferDescriptor {
            label: None,
            size: u64::from(size[0] * size[1] * 4),
            usage: horizon_vk::BufferUsages::COPY_DST | horizon_vk::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        let view = frame.create_view(&Default::default());
        blur.apply(device, queue, &mut encoder, &frame, &view, size, 2.0, None);
        blur.keep(&mut encoder, &frame, size, 2.0);
        encoder.copy_texture_to_buffer(
            frame.as_image_copy(),
            horizon_vk::TexelCopyBufferInfo {
                buffer: &out,
                layout: horizon_vk::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size[0] * 4),
                    rows_per_image: None,
                },
            },
            extent,
        );
        queue.submit([encoder.finish()]);
        out.slice(..).map_async(horizon_vk::MapMode::Read, |_| ());
        device
            .poll(horizon_vk::PollType::wait_indefinitely())
            .unwrap();
        out.slice(..).get_mapped_range().unwrap().to_vec()
    }

    /// Released between two screens, the blur makes its targets again and
    /// blurs the same.
    #[test]
    fn blurs_the_same_after_its_targets_were_released() {
        let _gpu = crate::gfx::test_gpu::lock();
        let instance = crate::gfx::test_gpu::instance();
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return;
        };
        let Ok((device, queue)) = pollster::block_on(adapter.request_device(&Default::default()))
        else {
            return;
        };
        let mut blur = MenuBlur::new(&device, horizon_vk::TextureFormat::Rgba8UnormSrgb, false);
        let size = [64, 8];
        let first = blurred(&device, &queue, &mut blur, size);
        // The stripes are blurred into greys.
        assert!(first.chunks(4).any(|p| p[0] != 0 && p[0] != 255));
        blur.release();
        assert_eq!(blurred(&device, &queue, &mut blur, size), first);
    }

    /// On a software adapter the blur runs at half size and still blurs the
    /// frame much as at full size: stripes two pixels wide turn to an even grey.
    #[test]
    fn the_half_size_blur_blurs_like_the_full_size_one() {
        let _gpu = crate::gfx::test_gpu::lock();
        let instance = crate::gfx::test_gpu::instance();
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return;
        };
        let Ok((device, queue)) = pollster::block_on(adapter.request_device(&Default::default()))
        else {
            return;
        };
        let format = horizon_vk::TextureFormat::Rgba8UnormSrgb;
        let size = [64, 8];
        let full = blurred(
            &device,
            &queue,
            &mut MenuBlur::new(&device, format, false),
            size,
        );
        let half = blurred(
            &device,
            &queue,
            &mut MenuBlur::new(&device, format, true),
            size,
        );
        // Away from the edges, both are within a few levels of the stripes' mean grey.
        for row in 0..size[1] as usize {
            for x in 8..56 {
                let at = (row * size[0] as usize + x) * 4;
                for (name, frame) in [("full", &full), ("half", &half)] {
                    let v = frame[at];
                    assert!((120..=136).contains(&v), "{name} size: {v} at ({x}, {row})");
                }
            }
        }
    }

    /// A paused menu's next frames draw the kept blurred frame exactly as it was blurred, at
    /// full size and at half size; a forgotten one is not drawn.
    #[test]
    fn a_kept_frame_draws_back_as_it_was_blurred() {
        let instance =
            horizon_vk::Instance::new(horizon_vk::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            return;
        };
        let Ok((device, queue)) = pollster::block_on(adapter.request_device(&Default::default()))
        else {
            return;
        };
        let size = [64, 8];
        let extent = horizon_vk::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        for software in [false, true] {
            let mut blur =
                MenuBlur::new(&device, horizon_vk::TextureFormat::Rgba8UnormSrgb, software);
            let first = blurred(&device, &queue, &mut blur, size);
            assert!(blur.kept(size, 2.0));
            assert!(!blur.kept(size, 3.0));
            let frame = device.create_texture(&horizon_vk::TextureDescriptor {
                label: None,
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: horizon_vk::TextureDimension::D2,
                format: horizon_vk::TextureFormat::Rgba8Unorm,
                usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT
                    | horizon_vk::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let out = device.create_buffer(&horizon_vk::BufferDescriptor {
                label: None,
                size: u64::from(size[0] * size[1] * 4),
                usage: horizon_vk::BufferUsages::COPY_DST | horizon_vk::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            blur.draw_kept(
                &device,
                &queue,
                &mut encoder,
                &frame.create_view(&Default::default()),
            );
            encoder.copy_texture_to_buffer(
                frame.as_image_copy(),
                horizon_vk::TexelCopyBufferInfo {
                    buffer: &out,
                    layout: horizon_vk::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(size[0] * 4),
                        rows_per_image: None,
                    },
                },
                extent,
            );
            queue.submit([encoder.finish()]);
            out.slice(..).map_async(horizon_vk::MapMode::Read, |_| ());
            device
                .poll(horizon_vk::PollType::wait_indefinitely())
                .unwrap();
            assert_eq!(out.slice(..).get_mapped_range().unwrap().to_vec(), first);
            blur.forget();
            assert!(!blur.kept(size, 2.0));
        }
    }

    #[test]
    fn box_blur_shader_validates() {
        let module = naga::front::wgsl::parse_str(include_str!("menu_blur.wgsl")).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
    }
}
