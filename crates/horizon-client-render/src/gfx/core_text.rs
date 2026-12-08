//! A resource pack's `core/text` on world text, as vanilla 26.3's `TEXT_POLYGON_OFFSET` and
//! `TEXT_SEE_THROUGH` draw text displays, name tags and their backgrounds.

use crate::core_shader::{CoreProgram, Glue};
use std::sync::Arc;

/// The entity vertices' light bytes are sky then block; vanilla's `UV2` is block then sky.
pub(crate) const WORLD_GLUE: Glue = Glue {
    inputs: &[
        ("Position", "vec3"),
        ("Color", "vec4"),
        ("UV0", "vec2"),
        ("UV2", "ivec2"),
    ],
    prelude: "layout(location = 0) in vec3 hz_pos;\n\
              layout(location = 1) in vec2 hz_uv;\n\
              layout(location = 3) in vec4 hz_color;\n\
              layout(location = 4) in uvec4 hz_light;",
    setup: "Position = hz_pos; Color = hz_color; UV0 = hz_uv; UV2 = ivec2(hz_light.y, hz_light.x);",
    finish: "",
    vertex_id: "int(gl_VertexIndex)",
};

pub(crate) const SEE_THROUGH_GLUE: Glue = Glue {
    inputs: &[("Position", "vec3"), ("Color", "vec4"), ("UV0", "vec2")],
    prelude: "layout(location = 0) in vec3 hz_pos;\n\
              layout(location = 1) in vec2 hz_uv;\n\
              layout(location = 3) in vec4 hz_color;",
    setup: "Position = hz_pos; Color = hz_color; UV0 = hz_uv;",
    finish: "",
    vertex_id: "int(gl_VertexIndex)",
};

#[derive(Default)]
pub struct TextShaders {
    pub gui: Option<Arc<CoreProgram>>,
    pub world: Option<Arc<CoreProgram>>,
    pub see_through: Option<Arc<CoreProgram>>,
}

#[derive(Clone, Copy)]
pub(super) struct PackBlocks {
    pub(super) globals: [u8; 48],
    pub(super) fog: [f32; 6],
}

impl super::Renderer {
    pub fn set_world_text_shaders(&mut self, shaders: &TextShaders) {
        self.core_text = CoreText::new(
            &self.device,
            self.output.frame.format,
            shaders.world.as_deref(),
            shaders.see_through.as_deref(),
            &self.entity_atlas,
            (&self.lightmap_view, &self.lightmap_sampler),
        );
    }

    pub(super) fn pack_blocks(
        &self,
        frame: &super::Frame,
        fog: [f32; 4],
        ends: [f32; 4],
    ) -> PackBlocks {
        let globals = crate::post_chain::Globals {
            glint_alpha: frame.glint_alpha,
            ..frame.post_effects.globals
        };
        let size = [self.config.width, self.config.height];
        PackBlocks {
            globals: globals.bytes(size, frame.post_effects.menu_blur_radius as i32),
            fog: [fog[0], fog[1], fog[2], fog[3], ends[0], ends[1]],
        }
    }

    pub(super) fn write_core_text(
        &self,
        pack: &PackBlocks,
        view: &super::View,
        pose: glam::Mat4,
        jitter: glam::Mat4,
        fog_color: [f32; 4],
    ) {
        let Some(core) = &self.core_text else {
            return;
        };
        let data =
            super::core_lines::uniforms(pack.globals, view, pose, jitter, 1.0, fog_color, pack.fog);
        self.queue.write_buffer(&core.uniform, 0, &data);
    }

    pub(super) fn bind_world_text(
        &self,
        pass: &mut horizon_vk::RenderPass<'_>,
        allowed: bool,
        see_through: bool,
    ) {
        let pack = self
            .core_text
            .as_ref()
            .filter(|_| allowed)
            .and_then(|core| {
                let pipeline = if see_through {
                    core.see_through.as_ref()
                } else {
                    core.polygon_offset.as_ref()
                };
                Some((pipeline?, &core.group))
            });
        match pack {
            Some((pipeline, group)) => {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, group, &[]);
            }
            None => pass.set_bind_group(0, &self.entity_group, &[]),
        }
    }
}

const BLOCK_OFFSETS: [u64; 4] = [0, 256, 512, 768];
const BLOCK_SIZES: [u64; 4] = [48, 64, 160, 48];

pub(super) struct CoreText {
    pub(super) polygon_offset: Option<horizon_vk::RenderPipeline>,
    pub(super) see_through: Option<horizon_vk::RenderPipeline>,
    pub(super) group: horizon_vk::BindGroup,
    uniform: horizon_vk::Buffer,
}

impl CoreText {
    pub(super) fn new(
        device: &horizon_vk::Device,
        format: horizon_vk::TextureFormat,
        world: Option<&CoreProgram>,
        see_through: Option<&CoreProgram>,
        atlas: &horizon_vk::TextureView,
        lightmap: (&horizon_vk::TextureView, &horizon_vk::Sampler),
    ) -> Option<Self> {
        if world.is_none() && see_through.is_none() {
            return None;
        }
        let validation = device.push_error_scope(horizon_vk::ErrorFilter::Validation);
        let internal = device.push_error_scope(horizon_vk::ErrorFilter::Internal);
        let buffer = |binding| horizon_vk::BindGroupLayoutEntry {
            binding,
            visibility: horizon_vk::ShaderStages::VERTEX_FRAGMENT,
            ty: horizon_vk::BindingType::Buffer {
                ty: horizon_vk::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: horizon_vk::BufferSize::new(BLOCK_SIZES[binding as usize]),
            },
            count: None,
        };
        let texture = |binding| horizon_vk::BindGroupLayoutEntry {
            binding,
            visibility: horizon_vk::ShaderStages::VERTEX_FRAGMENT,
            ty: horizon_vk::BindingType::Texture {
                sample_type: horizon_vk::TextureSampleType::Float { filterable: true },
                view_dimension: horizon_vk::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sampler = |binding| horizon_vk::BindGroupLayoutEntry {
            binding,
            visibility: horizon_vk::ShaderStages::VERTEX_FRAGMENT,
            ty: horizon_vk::BindingType::Sampler(horizon_vk::SamplerBindingType::Filtering),
            count: None,
        };
        let layout = device.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
            label: Some("Resource pack world text"),
            entries: &[
                buffer(0),
                buffer(1),
                buffer(2),
                buffer(3),
                texture(4),
                sampler(5),
                texture(8),
                sampler(9),
            ],
        });
        let uniform = device.create_buffer(&horizon_vk::BufferDescriptor {
            label: Some("Resource pack world text uniforms"),
            size: 1024,
            usage: horizon_vk::BufferUsages::UNIFORM | horizon_vk::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let glyphs = device.create_sampler(&horizon_vk::SamplerDescriptor {
            label: Some("Resource pack world text glyphs"),
            ..Default::default()
        });
        let mut resources: Vec<horizon_vk::BindGroupEntry> = (0..4)
            .map(|i| horizon_vk::BindGroupEntry {
                binding: i as u32,
                resource: horizon_vk::BindingResource::Buffer(horizon_vk::BufferBinding {
                    buffer: &uniform,
                    offset: BLOCK_OFFSETS[i],
                    size: horizon_vk::BufferSize::new(BLOCK_SIZES[i]),
                }),
            })
            .collect();
        resources.extend([
            horizon_vk::BindGroupEntry {
                binding: 4,
                resource: horizon_vk::BindingResource::TextureView(atlas),
            },
            horizon_vk::BindGroupEntry {
                binding: 5,
                resource: horizon_vk::BindingResource::Sampler(&glyphs),
            },
            horizon_vk::BindGroupEntry {
                binding: 8,
                resource: horizon_vk::BindingResource::TextureView(lightmap.0),
            },
            horizon_vk::BindGroupEntry {
                binding: 9,
                resource: horizon_vk::BindingResource::Sampler(lightmap.1),
            },
        ]);
        let group = device.create_bind_group(&horizon_vk::BindGroupDescriptor {
            label: Some("Resource pack world text"),
            layout: &layout,
            entries: &resources,
        });
        let pipeline_layout =
            device.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
                label: Some("Resource pack world text"),
                bind_group_layouts: &[Some(&layout)],
                ..Default::default()
            });
        let attributes = horizon_vk::vertex_attr_array![0=>Float32x3,1=>Float32x2,2=>Uint32,3=>Unorm8x4,4=>Uint8x4,5=>Snorm8x4,6=>Float32x2];
        let buffers = [Some(horizon_vk::VertexBufferLayout {
            array_stride: std::mem::size_of::<crate::mesher::Vertex>() as u64,
            step_mode: horizon_vk::VertexStepMode::Vertex,
            attributes: &attributes,
        })];
        let pipeline = |label, program: &CoreProgram, depth: horizon_vk::DepthStencilState| {
            let module = |module: &naga::Module| {
                device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
                    label: Some(label),
                    source: horizon_vk::ShaderSource::Naga(std::borrow::Cow::Owned(module.clone())),
                })
            };
            let (vertex, fragment) = (module(&program.vertex), module(&program.fragment));
            device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: horizon_vk::VertexState {
                    module: &vertex,
                    entry_point: Some("main"),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                primitive: horizon_vk::PrimitiveState {
                    cull_mode: Some(horizon_vk::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(depth),
                multisample: Default::default(),
                fragment: Some(horizon_vk::FragmentState {
                    module: &fragment,
                    entry_point: Some("main"),
                    compilation_options: Default::default(),
                    targets: &[Some(horizon_vk::ColorTargetState {
                        format,
                        blend: Some(horizon_vk::BlendState::ALPHA_BLENDING),
                        write_mask: horizon_vk::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let depth = |write, compare, bias| horizon_vk::DepthStencilState {
            format: horizon_vk::TextureFormat::Depth32Float,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias,
        };
        let offset = horizon_vk::DepthBiasState {
            constant: 10,
            slope_scale: 1.0,
            clamp: 0.0,
        };
        let polygon_offset = world.map(|program| {
            pipeline(
                "Resource pack polygon offset text",
                program,
                depth(true, horizon_vk::CompareFunction::GreaterEqual, offset),
            )
        });
        let see_through = see_through.map(|program| {
            pipeline(
                "Resource pack see-through text",
                program,
                depth(
                    false,
                    horizon_vk::CompareFunction::Always,
                    Default::default(),
                ),
            )
        });
        let internal = pollster::block_on(internal.pop());
        if let Some(e) = internal.or(pollster::block_on(validation.pop())) {
            log::warn!("the resource pack's world text shader is not used: {e}");
            return None;
        }
        Some(Self {
            polygon_offset,
            see_through,
            group,
            uniform,
        })
    }
}

#[cfg(test)]
mod tests;
