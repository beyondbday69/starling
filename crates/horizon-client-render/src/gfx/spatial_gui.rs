//! Spatial GUI offscreen HUD target and 3D world-space quad/cylinder renderer.

use crate::hud::{HudBatch, HudRenderer};
use glam::Mat4;
use horizon_vk::util::DeviceExt;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    /// RGBA8 in memory, red in the low byte on the CPU.
    pub color: u32,
}

/// Per-frame Spatial GUI payload carried by `HudBatch::spatial_gui`.
pub struct Batch {
    pub offscreen_hud: HudBatch,
    pub render_scale_percent: u32,
    pub linear_filtering: bool,
    pub anisotropic_filtering: bool,
    pub depth_test: bool,
    pub screen_vertices: Vec<Vertex>,
    pub shadow_vertices: Vec<Vertex>,
    pub gizmo_vertices: Vec<Vertex>,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    textured: u32,
    _pad: [u32; 3],
}

fn shader_source() -> String {
    include_str!("../hdr_light.wgsl").to_owned() + include_str!("spatial_gui.wgsl")
}

/// GPU resources for Spatial GUI offscreen capture and 3D world-space drawing.
pub struct SpatialGuiGpu {
    pipeline_no_depth: horizon_vk::RenderPipeline,
    pipeline_depth: horizon_vk::RenderPipeline,
    layout: horizon_vk::BindGroupLayout,
    globals_textured: horizon_vk::Buffer,
    globals_solid: horizon_vk::Buffer,
    sampler_nearest: horizon_vk::Sampler,
    sampler_linear: horizon_vk::Sampler,
    offscreen_size: [u32; 2],
    offscreen_format: horizon_vk::TextureFormat,
    offscreen_texture: Option<horizon_vk::Texture>,
    offscreen_view: Option<horizon_vk::TextureView>,
    offscreen_depth: Option<horizon_vk::TextureView>,
    _white_view: horizon_vk::TextureView,
    group_textured_nearest: Option<horizon_vk::BindGroup>,
    group_textured_linear: Option<horizon_vk::BindGroup>,
    group_solid: horizon_vk::BindGroup,
    vertex_buffer: Option<horizon_vk::Buffer>,
    vertex_capacity: usize,
}

impl SpatialGuiGpu {
    pub fn new(
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        target_format: horizon_vk::TextureFormat,
        linear_light: bool,
    ) -> Self {
        let shader = device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
            label: Some("Spatial GUI"),
            source: horizon_vk::ShaderSource::Wgsl(shader_source().into()),
        });
        let layout = device.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
            label: Some("Spatial GUI"),
            entries: &[
                horizon_vk::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: horizon_vk::ShaderStages::VERTEX_FRAGMENT,
                    ty: horizon_vk::BindingType::Buffer {
                        ty: horizon_vk::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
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
                    ty: horizon_vk::BindingType::Sampler(horizon_vk::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout =
            device.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
                label: Some("Spatial GUI"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            });

        let constants = [("FRAME_LINEAR", if linear_light { 1.0 } else { 0.0 })];
        let vertex_layout = horizon_vk::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: horizon_vk::VertexStepMode::Vertex,
            attributes: &[
                horizon_vk::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: horizon_vk::VertexFormat::Float32x3,
                },
                horizon_vk::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: horizon_vk::VertexFormat::Float32x2,
                },
                horizon_vk::VertexAttribute {
                    offset: 20,
                    shader_location: 2,
                    format: horizon_vk::VertexFormat::Unorm8x4,
                },
            ],
        };

        let make_pipeline = |depth_test: bool| {
            device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
                label: Some(if depth_test {
                    "Spatial GUI (depth)"
                } else {
                    "Spatial GUI (no depth)"
                }),
                layout: Some(&pipeline_layout),
                vertex: horizon_vk::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(vertex_layout.clone())],
                    compilation_options: Default::default(),
                },
                fragment: Some(horizon_vk::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(horizon_vk::ColorTargetState {
                        format: target_format,
                        blend: Some(horizon_vk::BlendState::ALPHA_BLENDING),
                        write_mask: horizon_vk::ColorWrites::ALL,
                    })],
                    compilation_options: horizon_vk::PipelineCompilationOptions {
                        constants: &constants,
                        ..Default::default()
                    },
                }),
                primitive: horizon_vk::PrimitiveState {
                    topology: horizon_vk::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: depth_test.then_some(horizon_vk::DepthStencilState {
                    format: horizon_vk::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(horizon_vk::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };

        let pipeline_no_depth = make_pipeline(false);
        let pipeline_depth = make_pipeline(true);

        let globals_textured = device.create_buffer(&horizon_vk::BufferDescriptor {
            label: Some("Spatial GUI globals (textured)"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: horizon_vk::BufferUsages::UNIFORM | horizon_vk::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_solid = device.create_buffer(&horizon_vk::BufferDescriptor {
            label: Some("Spatial GUI globals (solid)"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: horizon_vk::BufferUsages::UNIFORM | horizon_vk::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let sampler_nearest = device.create_sampler(&horizon_vk::SamplerDescriptor {
            label: Some("Spatial GUI nearest"),
            mag_filter: horizon_vk::FilterMode::Nearest,
            min_filter: horizon_vk::FilterMode::Nearest,
            ..Default::default()
        });
        let sampler_linear = device.create_sampler(&horizon_vk::SamplerDescriptor {
            label: Some("Spatial GUI linear"),
            mag_filter: horizon_vk::FilterMode::Linear,
            min_filter: horizon_vk::FilterMode::Linear,
            ..Default::default()
        });

        let white_tex = device.create_texture_with_data(
            queue,
            &horizon_vk::TextureDescriptor {
                label: Some("Spatial GUI white"),
                size: horizon_vk::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: horizon_vk::TextureDimension::D2,
                format: horizon_vk::TextureFormat::Rgba8Unorm,
                usage: horizon_vk::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            horizon_vk::util::TextureDataOrder::LayerMajor,
            &[255, 255, 255, 255],
        );
        let white_view = white_tex.create_view(&Default::default());
        let group_solid = device.create_bind_group(&horizon_vk::BindGroupDescriptor {
            label: Some("Spatial GUI solid"),
            layout: &layout,
            entries: &[
                horizon_vk::BindGroupEntry {
                    binding: 0,
                    resource: globals_solid.as_entire_binding(),
                },
                horizon_vk::BindGroupEntry {
                    binding: 1,
                    resource: horizon_vk::BindingResource::TextureView(&white_view),
                },
                horizon_vk::BindGroupEntry {
                    binding: 2,
                    resource: horizon_vk::BindingResource::Sampler(&sampler_nearest),
                },
            ],
        });

        Self {
            pipeline_no_depth,
            pipeline_depth,
            layout,
            globals_textured,
            globals_solid,
            sampler_nearest,
            sampler_linear,
            offscreen_size: [0, 0],
            offscreen_format: target_format,
            offscreen_texture: None,
            offscreen_view: None,
            offscreen_depth: None,
            _white_view: white_view,
            group_textured_nearest: None,
            group_textured_linear: None,
            group_solid,
            vertex_buffer: None,
            vertex_capacity: 0,
        }
    }

    fn ensure_offscreen(
        &mut self,
        device: &horizon_vk::Device,
        size: [u32; 2],
        format: horizon_vk::TextureFormat,
    ) {
        if self.offscreen_view.is_some()
            && self.offscreen_size == size
            && self.offscreen_format == format
        {
            return;
        }
        let tex = device.create_texture(&horizon_vk::TextureDescriptor {
            label: Some("Spatial GUI offscreen"),
            size: horizon_vk::Extent3d {
                width: size[0].max(1),
                height: size[1].max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: horizon_vk::TextureDimension::D2,
            format,
            usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT
                | horizon_vk::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let depth_tex = device.create_texture(&horizon_vk::TextureDescriptor {
            label: Some("Spatial GUI offscreen depth"),
            size: horizon_vk::Extent3d {
                width: size[0].max(1),
                height: size[1].max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: horizon_vk::TextureDimension::D2,
            format: horizon_vk::TextureFormat::Depth32Float,
            usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth_tex.create_view(&Default::default());

        let make_group = |sampler: &horizon_vk::Sampler, label: &str| {
            device.create_bind_group(&horizon_vk::BindGroupDescriptor {
                label: Some(label),
                layout: &self.layout,
                entries: &[
                    horizon_vk::BindGroupEntry {
                        binding: 0,
                        resource: self.globals_textured.as_entire_binding(),
                    },
                    horizon_vk::BindGroupEntry {
                        binding: 1,
                        resource: horizon_vk::BindingResource::TextureView(&view),
                    },
                    horizon_vk::BindGroupEntry {
                        binding: 2,
                        resource: horizon_vk::BindingResource::Sampler(sampler),
                    },
                ],
            })
        };

        self.group_textured_nearest =
            Some(make_group(&self.sampler_nearest, "Spatial GUI nearest"));
        self.group_textured_linear = Some(make_group(&self.sampler_linear, "Spatial GUI linear"));
        self.offscreen_texture = Some(tex);
        self.offscreen_view = Some(view);
        self.offscreen_depth = Some(depth_view);
        self.offscreen_size = size;
        self.offscreen_format = format;
    }

    /// Captures `batch.offscreen_hud` into the offscreen texture and uploads 3D vertices.
    pub(crate) fn prepare(
        &mut self,
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        encoder: &mut horizon_vk::CommandEncoder,
        hud_renderer: &mut HudRenderer,
        jacaranda: &super::jacaranda::Gpu,
        batch: &Batch,
        frame_size: [u32; 2],
        overlay_format: horizon_vk::TextureFormat,
        view_proj: Mat4,
    ) {
        let scale = (batch.render_scale_percent.clamp(25, 100) as f32) / 100.0;
        let tex_size = [
            ((frame_size[0] as f32 * scale).round() as u32).max(1),
            ((frame_size[1] as f32 * scale).round() as u32).max(1),
        ];
        self.ensure_offscreen(device, tex_size, overlay_format);

        if let (Some(view), Some(depth)) = (&self.offscreen_view, &self.offscreen_depth) {
            {
                let _clear = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
                    label: Some("Spatial GUI offscreen clear"),
                    color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: horizon_vk::Operations {
                            load: horizon_vk::LoadOp::Clear(horizon_vk::Color::TRANSPARENT),
                            store: horizon_vk::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    ..Default::default()
                });
            }
            hud_renderer.draw_range(
                encoder,
                view,
                None,
                depth,
                &batch.offscreen_hud,
                tex_size,
                0..batch.offscreen_hud.vertices.len() as u32,
                Some(jacaranda),
                None,
            );
        }

        let vp = view_proj.to_cols_array_2d();
        queue.write_buffer(
            &self.globals_textured,
            0,
            bytemuck::bytes_of(&Globals {
                view_proj: vp,
                textured: 1,
                _pad: [0; 3],
            }),
        );
        queue.write_buffer(
            &self.globals_solid,
            0,
            bytemuck::bytes_of(&Globals {
                view_proj: vp,
                textured: 0,
                _pad: [0; 3],
            }),
        );

        let total_verts =
            batch.shadow_vertices.len() + batch.screen_vertices.len() + batch.gizmo_vertices.len();
        if total_verts == 0 {
            return;
        }
        if total_verts > self.vertex_capacity {
            let cap = total_verts.next_power_of_two();
            self.vertex_buffer = Some(device.create_buffer(&horizon_vk::BufferDescriptor {
                label: Some("Spatial GUI vertices"),
                size: (cap * std::mem::size_of::<Vertex>()) as u64,
                usage: horizon_vk::BufferUsages::VERTEX | horizon_vk::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.vertex_capacity = cap;
        }
        if let Some(buf) = &self.vertex_buffer {
            let mut combined = Vec::with_capacity(total_verts);
            combined.extend_from_slice(&batch.shadow_vertices);
            combined.extend_from_slice(&batch.screen_vertices);
            combined.extend_from_slice(&batch.gizmo_vertices);
            queue.write_buffer(buf, 0, bytemuck::cast_slice(&combined));
        }
    }

    /// Draws the prepared 3D screen, drop shadow, and gizmo geometry into `target`.
    pub fn draw(
        &self,
        encoder: &mut horizon_vk::CommandEncoder,
        target: &horizon_vk::TextureView,
        depth: Option<&horizon_vk::TextureView>,
        batch: &Batch,
    ) {
        let shadow_count = batch.shadow_vertices.len() as u32;
        let screen_count = batch.screen_vertices.len() as u32;
        let gizmo_count = batch.gizmo_vertices.len() as u32;
        if shadow_count + screen_count + gizmo_count == 0 {
            return;
        }
        let Some(vbuf) = &self.vertex_buffer else {
            return;
        };
        let pipeline = if depth.is_some() && batch.depth_test {
            &self.pipeline_depth
        } else {
            &self.pipeline_no_depth
        };
        let tex_group = if batch.linear_filtering {
            self.group_textured_linear.as_ref()
        } else {
            self.group_textured_nearest.as_ref()
        };

        let mut pass = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
            label: Some("Spatial GUI 3D"),
            color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: horizon_vk::Operations {
                    load: horizon_vk::LoadOp::Load,
                    store: horizon_vk::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: depth.filter(|_| batch.depth_test).map(|view| {
                horizon_vk::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(horizon_vk::Operations {
                        load: horizon_vk::LoadOp::Load,
                        store: horizon_vk::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }
            }),
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, vbuf.slice(..));

        if shadow_count > 0 {
            pass.set_bind_group(0, &self.group_solid, &[]);
            pass.draw(0..shadow_count, 0..1);
        }
        if screen_count > 0
            && let Some(group) = tex_group
        {
            pass.set_bind_group(0, group, &[]);
            pass.draw(shadow_count..shadow_count + screen_count, 0..1);
        }
        if gizmo_count > 0 {
            pass.set_bind_group(0, &self.group_solid, &[]);
            pass.draw(
                shadow_count + screen_count..shadow_count + screen_count + gizmo_count,
                0..1,
            );
        }
    }
}
