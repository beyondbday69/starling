//! Spatial GUI offscreen HUD target and 3D world-space quad/cylinder renderer.

use crate::hud::{HudBatch, HudRenderer};
use glam::Mat4;
use wgpu::util::DeviceExt;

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
    pipeline_no_depth: wgpu::RenderPipeline,
    pipeline_depth: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    globals_textured: wgpu::Buffer,
    globals_solid: wgpu::Buffer,
    sampler_nearest: wgpu::Sampler,
    sampler_linear: wgpu::Sampler,
    offscreen_size: [u32; 2],
    offscreen_format: wgpu::TextureFormat,
    offscreen_texture: Option<wgpu::Texture>,
    offscreen_view: Option<wgpu::TextureView>,
    offscreen_depth: Option<wgpu::TextureView>,
    white_view: wgpu::TextureView,
    group_textured_nearest: Option<wgpu::BindGroup>,
    group_textured_linear: Option<wgpu::BindGroup>,
    group_solid: wgpu::BindGroup,
    vertex_buffer: Option<wgpu::Buffer>,
    vertex_capacity: usize,
}

impl SpatialGuiGpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
        linear_light: bool,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Spatial GUI"),
            source: wgpu::ShaderSource::Wgsl(shader_source().into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Spatial GUI"),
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
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Spatial GUI"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });

        let constants = [("FRAME_LINEAR", if linear_light { 1.0 } else { 0.0 })];
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset: 20,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Unorm8x4,
                },
            ],
        };

        let make_pipeline = |depth_test: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(if depth_test {
                    "Spatial GUI (depth)"
                } else {
                    "Spatial GUI (no depth)"
                }),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Some(vertex_layout.clone())],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target_format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &constants,
                        ..Default::default()
                    },
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: depth_test.then_some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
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

        let globals_textured = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Spatial GUI globals (textured)"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_solid = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Spatial GUI globals (solid)"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let sampler_nearest = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Spatial GUI nearest"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let sampler_linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Spatial GUI linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let white_tex = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("Spatial GUI white"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &[255, 255, 255, 255],
        );
        let white_view = white_tex.create_view(&Default::default());
        let group_solid = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Spatial GUI solid"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals_solid.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&white_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler_nearest),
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
            white_view,
            group_textured_nearest: None,
            group_textured_linear: None,
            group_solid,
            vertex_buffer: None,
            vertex_capacity: 0,
        }
    }

    fn ensure_offscreen(
        &mut self,
        device: &wgpu::Device,
        size: [u32; 2],
        format: wgpu::TextureFormat,
    ) {
        if self.offscreen_view.is_some()
            && self.offscreen_size == size
            && self.offscreen_format == format
        {
            return;
        }
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Spatial GUI offscreen"),
            size: wgpu::Extent3d {
                width: size[0].max(1),
                height: size[1].max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Spatial GUI offscreen depth"),
            size: wgpu::Extent3d {
                width: size[0].max(1),
                height: size[1].max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth_tex.create_view(&Default::default());

        let make_group = |sampler: &wgpu::Sampler, label: &str| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.globals_textured.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(sampler),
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
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        hud_renderer: &mut HudRenderer,
        jacaranda: &super::jacaranda::Gpu,
        batch: &Batch,
        frame_size: [u32; 2],
        overlay_format: wgpu::TextureFormat,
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
                let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Spatial GUI offscreen clear"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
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
            self.vertex_buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Spatial GUI vertices"),
                size: (cap * std::mem::size_of::<Vertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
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
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: Option<&wgpu::TextureView>,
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

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Spatial GUI 3D"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: depth.filter(|_| batch.depth_test).map(|view| {
                wgpu::RenderPassDepthStencilAttachment {
                    view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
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
