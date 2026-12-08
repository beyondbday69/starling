//! The entity outline (`LevelRenderer.entityOutlineTarget`): the glowing entities'
//! silhouettes in their team colours, drawn without depth so walls do not hide them
//! (`RenderTypes.outline`), the `entity_outline` post chain over them (`entity_sobel`, then
//! `entity_outline_box_blur` across and up), and `LevelRenderer.blitEntityOutline` onto
//! the frame after the hand.
use super::Vertex;

/// `entityOutlineTarget`'s `GpuFormat.RGBA8_UNORM`.
const FORMAT: horizon_vk::TextureFormat = horizon_vk::TextureFormat::Rgba8Unorm;

struct Targets {
    size: [u32; 2],
    /// `entityOutlineTarget`.
    outline: horizon_vk::TextureView,
    /// The chain's `swap` target.
    swap: horizon_vk::TextureView,
    /// What each pass reads: the outline (nearest), swap (bilinear), the outline
    /// (bilinear), swap (nearest).
    groups: [horizon_vk::BindGroup; 4],
}

pub(super) struct EntityOutline {
    silhouette: horizon_vk::RenderPipeline,
    /// Sobel, blur across, blur up (into `FORMAT`) and the blended blit (onto the frame).
    passes: [horizon_vk::RenderPipeline; 4],
    layout: horizon_vk::BindGroupLayout,
    nearest: horizon_vk::Sampler,
    bilinear: horizon_vk::Sampler,
    vertices: horizon_vk::Buffer,
    capacity: u64,
    quads: u32,
    /// The silhouettes posed on the GPU: first vertex in the entity buffer, quads.
    posed: (u32, u32),
    targets: Option<Targets>,
}

impl EntityOutline {
    /// `entity` draws the silhouettes with the entity shader's vertex stage and
    /// `fs_outline`; `format` is what it draws onto (`Renderer::overlay_format`).
    pub(super) fn new(
        device: &horizon_vk::Device,
        entity: (
            &horizon_vk::ShaderModule,
            &horizon_vk::PipelineLayout,
            &[Option<horizon_vk::VertexBufferLayout>],
        ),
        format: horizon_vk::TextureFormat,
    ) -> Self {
        let (entity_shader, entity_layout, entity_vertex) = entity;
        // RenderPipelines.OUTLINE_NO_CULL: no depth test, the colour replaced.
        let silhouette = device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
            label: Some("Entity outline silhouettes"),
            layout: Some(entity_layout),
            vertex: horizon_vk::VertexState {
                module: entity_shader,
                entry_point: Some("vs_entity"),
                compilation_options: Default::default(),
                buffers: entity_vertex,
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(horizon_vk::FragmentState {
                module: entity_shader,
                entry_point: Some("fs_outline"),
                compilation_options: Default::default(),
                targets: &[Some(FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let shader = device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
            label: Some("Entity outline"),
            source: horizon_vk::ShaderSource::Wgsl(include_str!("entity_outline.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
            label: Some("Entity outline bindings"),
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
            ],
        });
        let pipeline_layout =
            device.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
                label: Some("Entity outline"),
                bind_group_layouts: &[Some(&layout)],
                ..Default::default()
            });
        let pass = |entry: &str, target: horizon_vk::ColorTargetState| {
            device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pipeline_layout),
                vertex: horizon_vk::VertexState {
                    module: &shader,
                    entry_point: Some("vs_quad"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(horizon_vk::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(target)],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // BlendFunction.ENTITY_OUTLINE_BLIT over the colour only (write mask 7).
        let blit = horizon_vk::ColorTargetState {
            format,
            blend: Some(horizon_vk::BlendState {
                color: horizon_vk::BlendComponent {
                    src_factor: horizon_vk::BlendFactor::SrcAlpha,
                    dst_factor: horizon_vk::BlendFactor::OneMinusSrcAlpha,
                    operation: horizon_vk::BlendOperation::Add,
                },
                alpha: horizon_vk::BlendComponent {
                    src_factor: horizon_vk::BlendFactor::Zero,
                    dst_factor: horizon_vk::BlendFactor::One,
                    operation: horizon_vk::BlendOperation::Add,
                },
            }),
            write_mask: horizon_vk::ColorWrites::COLOR,
        };
        let sampler = |label, filter| {
            device.create_sampler(&horizon_vk::SamplerDescriptor {
                label: Some(label),
                mag_filter: filter,
                min_filter: filter,
                ..Default::default()
            })
        };
        Self {
            silhouette,
            passes: [
                pass("fs_sobel", FORMAT.into()),
                pass("fs_blur_x", FORMAT.into()),
                pass("fs_blur_y", FORMAT.into()),
                pass("fs_blit", blit),
            ],
            layout,
            nearest: sampler("Entity outline nearest", horizon_vk::FilterMode::Nearest),
            bilinear: sampler("Entity outline bilinear", horizon_vk::FilterMode::Linear),
            vertices: Self::vertex_buffer(device, 256),
            capacity: 256,
            quads: 0,
            posed: (0, 0),
            targets: None,
        }
    }

    fn vertex_buffer(device: &horizon_vk::Device, capacity: u64) -> horizon_vk::Buffer {
        device.create_buffer(&horizon_vk::BufferDescriptor {
            label: Some("Entity outline vertices"),
            size: capacity * std::mem::size_of::<Vertex>() as u64,
            usage: horizon_vk::BufferUsages::VERTEX | horizon_vk::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Uploads this frame's silhouettes (`LevelRenderer.currentFrameRendersEntityOutline`
    /// when there are any) and sizes the targets like the window. A frame with
    /// none gives the targets' video memory back until an entity glows again.
    /// `posed`: where the silhouettes posed on the GPU start in the entity
    /// buffer (`entity_skin`'s outline jobs), and how many quads they are.
    pub(super) fn prepare(
        &mut self,
        device: &horizon_vk::Device,
        uploads: &mut super::upload::Uploads,
        encoder: &mut horizon_vk::CommandEncoder,
        silhouettes: &[Vertex],
        posed: (u32, u32),
        size: [u32; 2],
    ) {
        self.quads = (silhouettes.len() / 4) as u32;
        self.posed = posed;
        if self.quads == 0 && posed.1 == 0 {
            self.targets = None;
            return;
        }
        let vertices = silhouettes.len() as u64;
        if vertices > self.capacity {
            self.capacity = vertices.next_power_of_two();
            self.vertices = Self::vertex_buffer(device, self.capacity);
        }
        if !silhouettes.is_empty() {
            uploads.buffer(
                encoder,
                &self.vertices,
                0,
                bytemuck::cast_slice(silhouettes),
            );
        }
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let texture = |label| {
            device
                .create_texture(&horizon_vk::TextureDescriptor {
                    label: Some(label),
                    size: horizon_vk::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: horizon_vk::TextureDimension::D2,
                    format: FORMAT,
                    usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT
                        | horizon_vk::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let outline = texture("Entity outline");
        let swap = texture("Entity outline swap");
        let group = |view: &horizon_vk::TextureView, sampler: &horizon_vk::Sampler| {
            device.create_bind_group(&horizon_vk::BindGroupDescriptor {
                label: Some("Entity outline pass"),
                layout: &self.layout,
                entries: &[
                    horizon_vk::BindGroupEntry {
                        binding: 0,
                        resource: horizon_vk::BindingResource::TextureView(view),
                    },
                    horizon_vk::BindGroupEntry {
                        binding: 1,
                        resource: horizon_vk::BindingResource::Sampler(sampler),
                    },
                ],
            })
        };
        let groups = [
            group(&outline, &self.nearest),
            group(&swap, &self.bilinear),
            group(&outline, &self.bilinear),
            group(&swap, &self.nearest),
        ];
        self.targets = Some(Targets {
            size,
            outline,
            swap,
            groups,
        });
    }

    /// `LevelRenderer.executeOutline`, the post chain and `blitEntityOutline` onto `frame`.
    pub(super) fn draw(
        &self,
        encoder: &mut horizon_vk::CommandEncoder,
        frame: &horizon_vk::TextureView,
        entity_group: &horizon_vk::BindGroup,
        indices: &horizon_vk::Buffer,
        entities: &horizon_vk::Buffer,
        mut timing: Option<&mut super::pack_timing::PassTiming>,
    ) {
        let Some(t) = self
            .targets
            .as_ref()
            .filter(|_| self.quads > 0 || self.posed.1 > 0)
        else {
            return;
        };
        let clear = horizon_vk::LoadOp::Clear(horizon_vk::Color::TRANSPARENT);
        {
            let mut pass = begin(
                encoder,
                "Entity outline",
                &t.outline,
                clear,
                timing.as_deref_mut(),
            );
            pass.set_pipeline(&self.silhouette);
            pass.set_bind_group(0, entity_group, &[]);
            pass.set_index_buffer(indices.slice(..), horizon_vk::IndexFormat::Uint32);
            if self.quads > 0 {
                pass.set_vertex_buffer(0, self.vertices.slice(..));
                pass.draw_indexed(0..self.quads * 6, 0, 0..1);
            }
            let (first, quads) = self.posed;
            if quads > 0 {
                pass.set_vertex_buffer(0, entities.slice(..));
                pass.draw_indexed(0..quads * 6, first as i32, 0..1);
            }
        }
        // post_effect/entity_outline.json; its last pass only copies swap back to the
        // outline target, so the blit reads swap.
        let steps = [
            ("Entity outline sobel", &t.swap, clear),
            ("Entity outline blur across", &t.outline, clear),
            ("Entity outline blur up", &t.swap, clear),
            ("Entity outline blit", frame, horizon_vk::LoadOp::Load),
        ];
        for (i, (label, view, load)) in steps.into_iter().enumerate() {
            let mut pass = begin(encoder, label, view, load, timing.as_deref_mut());
            pass.set_pipeline(&self.passes[i]);
            pass.set_bind_group(0, &t.groups[i], &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn begin<'e>(
    encoder: &'e mut horizon_vk::CommandEncoder,
    label: &str,
    view: &horizon_vk::TextureView,
    load: horizon_vk::LoadOp<horizon_vk::Color>,
    timing: Option<&mut super::pack_timing::PassTiming>,
) -> horizon_vk::RenderPass<'e> {
    let attachments = [Some(horizon_vk::RenderPassColorAttachment {
        view,
        resolve_target: None,
        depth_slice: None,
        ops: horizon_vk::Operations {
            load,
            store: horizon_vk::StoreOp::Store,
        },
    })];
    encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
        label: Some(label),
        timestamp_writes: timing.and_then(|t| t.writes(label)),
        color_attachments: &attachments,
        ..Default::default()
    })
}
