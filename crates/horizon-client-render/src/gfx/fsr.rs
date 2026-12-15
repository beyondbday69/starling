//! AMD FidelityFX Super Resolution 1.0 (FSR 1.0) spatial upscaling (EASU + RCAS).
//!
//! Provides [`FsrPipeline`] for Edge-Adaptive Spatial Upsampling (EASU) and Robust Contrast-Adaptive
//! Sharpening (RCAS), upscaling lower-resolution shader pack rendering to native display resolution.

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FsrConstants {
    pub src_size: [f32; 2],
    pub dst_size: [f32; 2],
    pub sharpness: f32,
    pub _pad: f32,
}

pub struct FsrPipeline {
    pub format: horizon_vk::TextureFormat,
    pub easu_pipeline: horizon_vk::RenderPipeline,
    pub rcas_pipeline: horizon_vk::RenderPipeline,
    pub integer_pipeline: horizon_vk::RenderPipeline,
    pub sgsr_pipeline: horizon_vk::RenderPipeline,
    pub bind_group_layout: horizon_vk::BindGroupLayout,
    pub sampler: horizon_vk::Sampler,
    pub uniform_buffer: horizon_vk::Buffer,
    pub intermediate_texture: Option<horizon_vk::Texture>,
    pub intermediate_target: Option<horizon_vk::TextureView>,
    pub intermediate_size: [u32; 2],
    pub last_constants: Option<FsrConstants>,
    pub cached_easu_bind_group: Option<(horizon_vk::TextureView, [u32; 2], horizon_vk::BindGroup)>,
    pub cached_rcas_bind_group: Option<horizon_vk::BindGroup>,
    pub cached_rcas_standalone_bind_group:
        Option<(horizon_vk::TextureView, [u32; 2], horizon_vk::BindGroup)>,
    pub cached_integer_bind_group:
        Option<(horizon_vk::TextureView, [u32; 2], horizon_vk::BindGroup)>,
    pub cached_sgsr_bind_group: Option<(horizon_vk::TextureView, [u32; 2], horizon_vk::BindGroup)>,
}

impl FsrPipeline {
    /// Builds the FSR 1.0 EASU and RCAS render pipelines for a render target of `format`.
    pub fn new(device: &horizon_vk::Device, format: horizon_vk::TextureFormat) -> Self {
        let shader = device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
            label: Some("FSR 1.0 Shader Module"),
            source: horizon_vk::ShaderSource::Wgsl(include_str!("fsr.wgsl").into()),
        });

        let bind_group_layout =
            device.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
                label: Some("FSR Bind Group Layout"),
                entries: &[
                    horizon_vk::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: horizon_vk::ShaderStages::FRAGMENT,
                        ty: horizon_vk::BindingType::Buffer {
                            ty: horizon_vk::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: Some(
                                std::num::NonZeroU64::new(
                                    std::mem::size_of::<FsrConstants>() as u64
                                )
                                .expect("non-zero size"),
                            ),
                        },
                        count: None,
                    },
                    horizon_vk::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: horizon_vk::ShaderStages::FRAGMENT,
                        ty: horizon_vk::BindingType::Texture {
                            sample_type: horizon_vk::TextureSampleType::Float { filterable: true },
                            view_dimension: horizon_vk::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    horizon_vk::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: horizon_vk::ShaderStages::FRAGMENT,
                        ty: horizon_vk::BindingType::Sampler(
                            horizon_vk::SamplerBindingType::Filtering,
                        ),
                        count: None,
                    },
                ],
            });

        let pipeline_layout =
            device.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
                label: Some("FSR Pipeline Layout"),
                bind_group_layouts: &[Some(&bind_group_layout)],
                ..Default::default()
            });

        let easu_pipeline = device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
            label: Some("FSR EASU Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: horizon_vk::VertexState {
                module: &shader,
                entry_point: Some("vs_fsr"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(horizon_vk::FragmentState {
                module: &shader,
                entry_point: Some("fs_easu"),
                compilation_options: Default::default(),
                targets: &[Some(horizon_vk::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: horizon_vk::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let rcas_pipeline = device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
            label: Some("FSR RCAS Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: horizon_vk::VertexState {
                module: &shader,
                entry_point: Some("vs_fsr"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(horizon_vk::FragmentState {
                module: &shader,
                entry_point: Some("fs_rcas"),
                compilation_options: Default::default(),
                targets: &[Some(horizon_vk::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: horizon_vk::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let integer_pipeline =
            device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
                label: Some("Shader Integer Scaling Pipeline"),
                layout: Some(&pipeline_layout),
                vertex: horizon_vk::VertexState {
                    module: &shader,
                    entry_point: Some("vs_fsr"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(horizon_vk::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_integer"),
                    compilation_options: Default::default(),
                    targets: &[Some(horizon_vk::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: horizon_vk::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });

        let sgsr_pipeline = device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
            label: Some("SGSR v1 Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: horizon_vk::VertexState {
                module: &shader,
                entry_point: Some("vs_fsr"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(horizon_vk::FragmentState {
                module: &shader,
                entry_point: Some("fs_sgsr"),
                compilation_options: Default::default(),
                targets: &[Some(horizon_vk::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: horizon_vk::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let sampler = device.create_sampler(&horizon_vk::SamplerDescriptor {
            label: Some("FSR Linear Sampler"),
            address_mode_u: horizon_vk::AddressMode::ClampToEdge,
            address_mode_v: horizon_vk::AddressMode::ClampToEdge,
            address_mode_w: horizon_vk::AddressMode::ClampToEdge,
            mag_filter: horizon_vk::FilterMode::Linear,
            min_filter: horizon_vk::FilterMode::Linear,
            mipmap_filter: horizon_vk::MipmapFilterMode::Nearest,
            ..Default::default()
        });

        let uniform_buffer = device.create_buffer(&horizon_vk::BufferDescriptor {
            label: Some("FSR Constants Uniform Buffer"),
            size: std::mem::size_of::<FsrConstants>() as u64,
            usage: horizon_vk::BufferUsages::UNIFORM | horizon_vk::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            format,
            easu_pipeline,
            rcas_pipeline,
            integer_pipeline,
            sgsr_pipeline,
            bind_group_layout,
            sampler,
            uniform_buffer,
            intermediate_texture: None,
            intermediate_target: None,
            intermediate_size: [0, 0],
            last_constants: None,
            cached_easu_bind_group: None,
            cached_rcas_bind_group: None,
            cached_rcas_standalone_bind_group: None,
            cached_integer_bind_group: None,
            cached_sgsr_bind_group: None,
        }
    }

    /// Drops cached bind groups that reference external source texture views.
    pub fn invalidate_sources(&mut self) {
        self.cached_easu_bind_group = None;
        self.cached_rcas_standalone_bind_group = None;
        self.cached_integer_bind_group = None;
        self.cached_sgsr_bind_group = None;
    }

    /// Resizes the intermediate render target to `dst_size`.
    pub fn resize(&mut self, device: &horizon_vk::Device, dst_size: [u32; 2]) {
        if self.intermediate_size == dst_size && self.intermediate_target.is_some() {
            return;
        }
        self.invalidate_sources();
        self.cached_rcas_bind_group = None;
        self.intermediate_size = dst_size;
        let texture = device.create_texture(&horizon_vk::TextureDescriptor {
            label: Some("FSR intermediate target"),
            size: horizon_vk::Extent3d {
                width: dst_size[0].max(1),
                height: dst_size[1].max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: horizon_vk::TextureDimension::D2,
            format: self.format,
            usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT
                | horizon_vk::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        self.intermediate_target = Some(texture.create_view(&Default::default()));
        self.intermediate_texture = Some(texture);
    }

    /// Executes FSR 1.0 two-pass upscaling:
    /// 1. EASU: reconstructed upsampling from `src` at `src_size` into intermediate target at `dst_size`.
    /// 2. RCAS: contrast-adaptive sharpening from intermediate target directly into `dst` at `dst_size`.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        encoder: &mut horizon_vk::CommandEncoder,
        src: &horizon_vk::TextureView,
        dst: &horizon_vk::TextureView,
        src_size: [u32; 2],
        dst_size: [u32; 2],
        sharpness: f32,
    ) {
        self.resize(device, dst_size);
        let intermediate = self
            .intermediate_target
            .as_ref()
            .expect("intermediate target allocated");

        let constants = FsrConstants {
            src_size: [src_size[0] as f32, src_size[1] as f32],
            dst_size: [dst_size[0] as f32, dst_size[1] as f32],
            sharpness: sharpness.clamp(0.0, 1.0),
            _pad: 0.0,
        };
        if self.last_constants != Some(constants) {
            queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&constants));
            self.last_constants = Some(constants);
        }

        // Pass 1: EASU (src -> intermediate)
        if self
            .cached_easu_bind_group
            .as_ref()
            .is_none_or(|(v, s, _)| v != src || *s != src_size)
        {
            self.cached_easu_bind_group = Some((
                src.clone(),
                src_size,
                device.create_bind_group(&horizon_vk::BindGroupDescriptor {
                    label: Some("FSR EASU Bind Group"),
                    layout: &self.bind_group_layout,
                    entries: &[
                        horizon_vk::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform_buffer.as_entire_binding(),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 1,
                            resource: horizon_vk::BindingResource::TextureView(src),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 2,
                            resource: horizon_vk::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                }),
            ));
        }
        let (_, _, easu_bind_group) = self.cached_easu_bind_group.as_ref().unwrap();

        {
            let mut rp = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
                label: Some("FSR EASU Pass"),
                color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                    view: intermediate,
                    resolve_target: None,
                    depth_slice: None,
                    ops: horizon_vk::Operations {
                        load: horizon_vk::LoadOp::Clear(horizon_vk::Color::TRANSPARENT),
                        store: horizon_vk::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            rp.set_pipeline(&self.easu_pipeline);
            rp.set_bind_group(0, easu_bind_group, &[]);
            rp.draw(0..3, 0..1);
        }

        // Pass 2: RCAS (intermediate -> dst)
        if self.cached_rcas_bind_group.is_none() {
            let intermediate = self
                .intermediate_target
                .as_ref()
                .expect("intermediate target allocated");
            self.cached_rcas_bind_group =
                Some(device.create_bind_group(&horizon_vk::BindGroupDescriptor {
                    label: Some("FSR RCAS Bind Group"),
                    layout: &self.bind_group_layout,
                    entries: &[
                        horizon_vk::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform_buffer.as_entire_binding(),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 1,
                            resource: horizon_vk::BindingResource::TextureView(intermediate),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 2,
                            resource: horizon_vk::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                }));
        }
        let rcas_bind_group = self.cached_rcas_bind_group.as_ref().unwrap();

        {
            let mut rp = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
                label: Some("FSR RCAS Pass"),
                color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                    view: dst,
                    resolve_target: None,
                    depth_slice: None,
                    ops: horizon_vk::Operations {
                        load: horizon_vk::LoadOp::Clear(horizon_vk::Color::TRANSPARENT),
                        store: horizon_vk::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            rp.set_pipeline(&self.rcas_pipeline);
            rp.set_bind_group(0, rcas_bind_group, &[]);
            rp.draw(0..3, 0..1);
        }
    }

    /// Executes standalone RCAS sharpening directly from `src` to `dst` at `size`.
    pub fn run_rcas(
        &mut self,
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        encoder: &mut horizon_vk::CommandEncoder,
        src: &horizon_vk::TextureView,
        dst: &horizon_vk::TextureView,
        size: [u32; 2],
        sharpness: f32,
    ) {
        let constants = FsrConstants {
            src_size: [size[0] as f32, size[1] as f32],
            dst_size: [size[0] as f32, size[1] as f32],
            sharpness: sharpness.clamp(0.0, 1.0),
            _pad: 0.0,
        };
        if self.last_constants != Some(constants) {
            queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&constants));
            self.last_constants = Some(constants);
        }

        if self
            .cached_rcas_standalone_bind_group
            .as_ref()
            .is_none_or(|(v, s, _)| v != src || *s != size)
        {
            self.cached_rcas_standalone_bind_group = Some((
                src.clone(),
                size,
                device.create_bind_group(&horizon_vk::BindGroupDescriptor {
                    label: Some("FSR RCAS Standalone Bind Group"),
                    layout: &self.bind_group_layout,
                    entries: &[
                        horizon_vk::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform_buffer.as_entire_binding(),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 1,
                            resource: horizon_vk::BindingResource::TextureView(src),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 2,
                            resource: horizon_vk::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                }),
            ));
        }
        let (_, _, rcas_bind_group) = self.cached_rcas_standalone_bind_group.as_ref().unwrap();

        let mut rp = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
            label: Some("FSR RCAS Standalone Pass"),
            color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                view: dst,
                resolve_target: None,
                depth_slice: None,
                ops: horizon_vk::Operations {
                    load: horizon_vk::LoadOp::Clear(horizon_vk::Color::TRANSPARENT),
                    store: horizon_vk::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        rp.set_pipeline(&self.rcas_pipeline);
        rp.set_bind_group(0, rcas_bind_group, &[]);
        rp.draw(0..3, 0..1);
    }

    /// Executes integer scaling directly from `src` at `src_size` to `dst` at `dst_size`.
    pub fn run_integer(
        &mut self,
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        encoder: &mut horizon_vk::CommandEncoder,
        src: &horizon_vk::TextureView,
        dst: &horizon_vk::TextureView,
        src_size: [u32; 2],
        dst_size: [u32; 2],
    ) {
        let constants = FsrConstants {
            src_size: [src_size[0] as f32, src_size[1] as f32],
            dst_size: [dst_size[0] as f32, dst_size[1] as f32],
            sharpness: 0.0,
            _pad: 0.0,
        };
        if self.last_constants != Some(constants) {
            queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&constants));
            self.last_constants = Some(constants);
        }

        if self
            .cached_integer_bind_group
            .as_ref()
            .is_none_or(|(v, s, _)| v != src || *s != src_size)
        {
            self.cached_integer_bind_group = Some((
                src.clone(),
                src_size,
                device.create_bind_group(&horizon_vk::BindGroupDescriptor {
                    label: Some("Shader Integer Scaling Bind Group"),
                    layout: &self.bind_group_layout,
                    entries: &[
                        horizon_vk::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform_buffer.as_entire_binding(),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 1,
                            resource: horizon_vk::BindingResource::TextureView(src),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 2,
                            resource: horizon_vk::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                }),
            ));
        }
        let (_, _, bind_group) = self.cached_integer_bind_group.as_ref().unwrap();

        let mut rp = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
            label: Some("Shader Integer Scaling Pass"),
            color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                view: dst,
                resolve_target: None,
                depth_slice: None,
                ops: horizon_vk::Operations {
                    load: horizon_vk::LoadOp::Clear(horizon_vk::Color::BLACK),
                    store: horizon_vk::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        rp.set_pipeline(&self.integer_pipeline);
        rp.set_bind_group(0, bind_group, &[]);
        rp.draw(0..3, 0..1);
    }

    /// Executes Qualcomm SGSR v1 single-pass spatial upscaling from `src` at `src_size`
    /// directly to `dst` at `dst_size` without an intermediate render target.
    #[allow(clippy::too_many_arguments)]
    pub fn run_sgsr(
        &mut self,
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        encoder: &mut horizon_vk::CommandEncoder,
        src: &horizon_vk::TextureView,
        dst: &horizon_vk::TextureView,
        src_size: [u32; 2],
        dst_size: [u32; 2],
        sharpness: f32,
    ) {
        let constants = FsrConstants {
            src_size: [src_size[0] as f32, src_size[1] as f32],
            dst_size: [dst_size[0] as f32, dst_size[1] as f32],
            sharpness: sharpness.clamp(0.0, 1.0),
            _pad: 0.0,
        };
        if self.last_constants != Some(constants) {
            queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&constants));
            self.last_constants = Some(constants);
        }

        if self
            .cached_sgsr_bind_group
            .as_ref()
            .is_none_or(|(v, s, _)| v != src || *s != src_size)
        {
            self.cached_sgsr_bind_group = Some((
                src.clone(),
                src_size,
                device.create_bind_group(&horizon_vk::BindGroupDescriptor {
                    label: Some("SGSR v1 Bind Group"),
                    layout: &self.bind_group_layout,
                    entries: &[
                        horizon_vk::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform_buffer.as_entire_binding(),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 1,
                            resource: horizon_vk::BindingResource::TextureView(src),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 2,
                            resource: horizon_vk::BindingResource::Sampler(&self.sampler),
                        },
                    ],
                }),
            ));
        }
        let (_, _, bind_group) = self.cached_sgsr_bind_group.as_ref().unwrap();

        let mut rp = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
            label: Some("SGSR v1 Pass"),
            color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                view: dst,
                resolve_target: None,
                depth_slice: None,
                ops: horizon_vk::Operations {
                    load: horizon_vk::LoadOp::Clear(horizon_vk::Color::TRANSPARENT),
                    store: horizon_vk::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        rp.set_pipeline(&self.sgsr_pipeline);
        rp.set_bind_group(0, bind_group, &[]);
        rp.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::test_gpu;

    fn readback_rgba8(
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        tex: &horizon_vk::Texture,
        width: u32,
        height: u32,
    ) -> Vec<u8> {
        let bytes_per_row = (width * 4).div_ceil(horizon_vk::COPY_BYTES_PER_ROW_ALIGNMENT)
            * horizon_vk::COPY_BYTES_PER_ROW_ALIGNMENT;
        let staging = device.create_buffer(&horizon_vk::BufferDescriptor {
            label: Some("fsr test readback"),
            size: u64::from(bytes_per_row * height),
            usage: horizon_vk::BufferUsages::COPY_DST | horizon_vk::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&horizon_vk::CommandEncoderDescriptor {
            label: Some("fsr test readback encoder"),
        });
        encoder.copy_texture_to_buffer(
            horizon_vk::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: horizon_vk::Origin3d::ZERO,
                aspect: horizon_vk::TextureAspect::All,
            },
            horizon_vk::TexelCopyBufferInfo {
                buffer: &staging,
                layout: horizon_vk::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            horizon_vk::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(horizon_vk::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = device.poll(horizon_vk::PollType::wait_indefinitely());
        rx.recv().unwrap().unwrap();

        let data = slice.get_mapped_range().unwrap();
        let mut out = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height {
            let start = (row * bytes_per_row) as usize;
            out.extend_from_slice(&data[start..start + (width * 4) as usize]);
        }
        staging.unmap();
        out
    }

    #[test]
    fn fsr_all_modes_produce_non_black_output_without_validation_errors() {
        let _guard = test_gpu::lock();
        let Some((_adapter, device, queue)) = test_gpu::optional_device() else {
            return;
        };

        let format = horizon_vk::TextureFormat::Rgba8UnormSrgb;
        let src_size = [2u32, 2u32];
        let dst_size = [4u32, 4u32];

        let src_tex = device.create_texture(&horizon_vk::TextureDescriptor {
            label: Some("fsr test src"),
            size: horizon_vk::Extent3d {
                width: src_size[0],
                height: src_size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: horizon_vk::TextureDimension::D2,
            format,
            usage: horizon_vk::TextureUsages::TEXTURE_BINDING | horizon_vk::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let src_pixels: [u8; 16] = [
            255, 64, 32, 255, 255, 64, 32, 255, 255, 64, 32, 255, 255, 64, 32, 255,
        ];
        queue.write_texture(
            horizon_vk::TexelCopyTextureInfo {
                texture: &src_tex,
                mip_level: 0,
                origin: horizon_vk::Origin3d::ZERO,
                aspect: horizon_vk::TextureAspect::All,
            },
            &src_pixels,
            horizon_vk::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(src_size[0] * 4),
                rows_per_image: Some(src_size[1]),
            },
            horizon_vk::Extent3d {
                width: src_size[0],
                height: src_size[1],
                depth_or_array_layers: 1,
            },
        );
        let src_view = src_tex.create_view(&horizon_vk::TextureViewDescriptor::default());

        let dst_tex = device.create_texture(&horizon_vk::TextureDescriptor {
            label: Some("fsr test dst"),
            size: horizon_vk::Extent3d {
                width: dst_size[0],
                height: dst_size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: horizon_vk::TextureDimension::D2,
            format,
            usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT
                | horizon_vk::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let dst_view = dst_tex.create_view(&horizon_vk::TextureViewDescriptor::default());

        let mut fsr = FsrPipeline::new(&device, format);

        for mode in ["fsr", "sgsr", "integer", "rcas"] {
            let validation = device.push_error_scope(horizon_vk::ErrorFilter::Validation);
            let mut encoder =
                device.create_command_encoder(&horizon_vk::CommandEncoderDescriptor {
                    label: Some(mode),
                });
            match mode {
                "fsr" => fsr.run(
                    &device,
                    &queue,
                    &mut encoder,
                    &src_view,
                    &dst_view,
                    src_size,
                    dst_size,
                    0.5,
                ),
                "sgsr" => fsr.run_sgsr(
                    &device,
                    &queue,
                    &mut encoder,
                    &src_view,
                    &dst_view,
                    src_size,
                    dst_size,
                    0.5,
                ),
                "integer" => fsr.run_integer(
                    &device,
                    &queue,
                    &mut encoder,
                    &src_view,
                    &dst_view,
                    src_size,
                    dst_size,
                ),
                "rcas" => fsr.run_rcas(
                    &device,
                    &queue,
                    &mut encoder,
                    &src_view,
                    &dst_view,
                    dst_size,
                    0.5,
                ),
                _ => unreachable!(),
            }
            queue.submit(Some(encoder.finish()));
            let err = pollster::block_on(validation.pop());
            assert!(err.is_none(), "{mode} validation error: {err:?}");

            let pixels = readback_rgba8(&device, &queue, &dst_tex, dst_size[0], dst_size[1]);
            let has_non_black = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[0] > 50 || px[1] > 10 || px[2] > 5);
            assert!(
                has_non_black,
                "{mode} produced black/dark output: {:?}",
                &pixels[..16]
            );
        }
    }
}
