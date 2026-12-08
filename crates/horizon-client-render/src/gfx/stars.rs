//! The night sky's stars, built once into a static vertex buffer as
//! `SkyRenderer.buildStars` does, and drawn each frame with one small uniform
//! (the sky's rotation and the star brightness) instead of being regenerated
//! and uploaded every frame.
use glam::{Mat4, Vec3};
use horizon_core::random::RandomSource;
use horizon_vk::util::DeviceExt;

/// `SkyRenderer.buildStars` with its fixed seed: up to 1500 quads on a
/// sphere of radius 100, each turned to face the centre and spun about its
/// own axis, as triangles (two per quad).
pub fn star_triangles() -> Vec<[f32; 3]> {
    let mut random = horizon_core::random::LegacyRandom::new(10842);
    let mut out = Vec::with_capacity(1500 * 6);
    for _ in 0..1500 {
        let x = random.next_float() * 2.0 - 1.0;
        let y = random.next_float() * 2.0 - 1.0;
        let z = random.next_float() * 2.0 - 1.0;
        let size = 0.15 + random.next_float() * 0.1;
        let l = x * x + y * y + z * z;
        if l <= 0.010_000_001 || l >= 1.0 {
            continue;
        }
        let center = Vec3::new(x, y, z).normalize() * 100.0;
        let z_rot = (random.next_double() * std::f64::consts::TAU) as f32;
        // Matrix3f.rotateTowards(-center, up).rotateZ(-zRot).
        let forward = -center.normalize();
        let right = Vec3::Y.cross(forward).normalize_or(Vec3::X);
        let up = forward.cross(right);
        let (s, c) = (-z_rot).sin_cos();
        let (r2, u2) = (right * c + up * s, up * c - right * s);
        let corner = |a: f32, b: f32| (center + r2 * a + u2 * b).to_array();
        let quad = [
            corner(size, -size),
            corner(size, size),
            corner(-size, size),
            corner(-size, -size),
        ];
        out.extend([quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]]);
    }
    out
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    clip_from_sky: [[f32; 4]; 4],
    color: [f32; 4],
    hdr_settings: [f32; 4],
    hdr_gains: [f32; 4],
    hdr_light: [f32; 4],
}

/// The stars' pipeline descriptor, handed to `make`.
fn with_descriptor<R>(
    (layout, shader, format, linear): (
        &horizon_vk::PipelineLayout,
        &horizon_vk::ShaderModule,
        horizon_vk::TextureFormat,
        bool,
    ),
    (label, vertex, depth_compare): (&str, &str, horizon_vk::CompareFunction),
    make: impl FnOnce(&horizon_vk::RenderPipelineDescriptor<'_>) -> R,
) -> R {
    let attributes = horizon_vk::vertex_attr_array![0 => Float32x3];
    make(&horizon_vk::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: horizon_vk::VertexState {
            module: shader,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: &[Some(horizon_vk::VertexBufferLayout {
                array_stride: 12,
                step_mode: horizon_vk::VertexStepMode::Vertex,
                attributes: &attributes,
            })],
        },
        primitive: horizon_vk::PrimitiveState {
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(horizon_vk::DepthStencilState {
            format: horizon_vk::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(depth_compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(horizon_vk::FragmentState {
            module: shader,
            entry_point: Some("fs_stars"),
            compilation_options: horizon_vk::PipelineCompilationOptions {
                constants: &super::linear_blend::frame_constants(format, linear),
                ..Default::default()
            },
            targets: &[Some(horizon_vk::ColorTargetState {
                format,
                // RenderPipelines.STARS: the celestial blend (src alpha, one), with the
                // colour premultiplied in fs_stars, so its alpha can carry HDR's mark.
                blend: Some(horizon_vk::BlendState {
                    color: horizon_vk::BlendComponent {
                        src_factor: horizon_vk::BlendFactor::One,
                        dst_factor: horizon_vk::BlendFactor::One,
                        operation: horizon_vk::BlendOperation::Add,
                    },
                    alpha: horizon_vk::BlendComponent::REPLACE,
                }),
                write_mask: horizon_vk::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) struct Stars {
    pipeline: horizon_vk::RenderPipeline,
    layout: horizon_vk::PipelineLayout,
    shader: horizon_vk::ShaderModule,
    group: horizon_vk::BindGroup,
    uniform: horizon_vk::Buffer,
    vertices: horizon_vk::Buffer,
    count: u32,
    /// Whether the frame holds linear light.
    linear: bool,
}

impl Stars {
    /// The stars onto a frame of `format`, holding linear light when `linear`.
    pub(super) fn new(
        device: &horizon_vk::Device,
        (format, linear): (horizon_vk::TextureFormat, bool),
    ) -> Self {
        let triangles = star_triangles();
        let vertices = device.create_buffer_init(&horizon_vk::util::BufferInitDescriptor {
            label: Some("Stars vertex buffer"),
            contents: bytemuck::cast_slice(&triangles),
            usage: horizon_vk::BufferUsages::VERTEX,
        });
        let uniform = device.create_buffer(&horizon_vk::BufferDescriptor {
            label: Some("Stars rotation and brightness"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: horizon_vk::BufferUsages::UNIFORM | horizon_vk::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
            label: Some("Stars bindings"),
            entries: &[horizon_vk::BindGroupLayoutEntry {
                binding: 0,
                visibility: horizon_vk::ShaderStages::VERTEX_FRAGMENT,
                ty: horizon_vk::BindingType::Buffer {
                    ty: horizon_vk::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let group = device.create_bind_group(&horizon_vk::BindGroupDescriptor {
            label: Some("Stars resources"),
            layout: &layout,
            entries: &[horizon_vk::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
            label: Some("Stars shader"),
            source: horizon_vk::ShaderSource::Wgsl(
                (include_str!("../hdr_light.wgsl").to_owned() + include_str!("stars.wgsl")).into(),
            ),
        });
        let pipeline_layout =
            device.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
                label: Some("Stars layout"),
                bind_group_layouts: &[Some(&layout)],
                ..Default::default()
            });
        let pipeline = with_descriptor(
            (&pipeline_layout, &shader, format, linear),
            ("Stars", "vs_stars", horizon_vk::CompareFunction::Always),
            |descriptor| device.create_render_pipeline(descriptor),
        );
        Self {
            pipeline,
            layout: pipeline_layout,
            shader,
            group,
            uniform,
            vertices,
            count: triangles.len() as u32,
            linear,
        }
    }

    /// This frame's sky rotation (camera-relative world from star space,
    /// times the view projection) and star brightness.
    pub(super) fn prepare(
        &self,
        uploads: &mut super::upload::Uploads,
        encoder: &mut horizon_vk::CommandEncoder,
        clip_from_sky: Mat4,
        brightness: f32,
        globals: &super::Globals,
    ) {
        let b = brightness.clamp(0.0, 1.0);
        let uniform = Uniform {
            clip_from_sky: clip_from_sky.to_cols_array_2d(),
            color: [b; 4],
            hdr_settings: globals.hdr_settings,
            hdr_gains: globals.hdr_gains,
            hdr_light: globals.hdr_light,
        };
        uploads.buffer(encoder, &self.uniform, 0, bytemuck::bytes_of(&uniform));
    }

    /// The stars at the far plane, for the sky drawn after solid terrain (`late_sky`). None
    /// where the device refuses it.
    pub(super) fn late_pipeline(
        &self,
        kept: &super::reuse::On<'_>,
        format: horizon_vk::TextureFormat,
    ) -> Option<horizon_vk::RenderPipeline> {
        with_descriptor(
            (&self.layout, &self.shader, format, self.linear),
            (
                "Late stars",
                "vs_stars_late",
                horizon_vk::CompareFunction::GreaterEqual,
            ),
            |descriptor| kept.try_create_render_pipeline(descriptor),
        )
    }

    #[horizon_mod_api_macros::replaceable]
    pub(super) fn draw(&self, pass: &mut horizon_vk::RenderPass<'_>) {
        self.draw_through(pass, &self.pipeline);
    }

    pub(super) fn draw_through(
        &self,
        pass: &mut horizon_vk::RenderPass<'_>,
        pipeline: &horizon_vk::RenderPipeline,
    ) {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(0..self.count, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_lie_on_the_sky_sphere_as_whole_quads() {
        let triangles = star_triangles();
        // About 52% of the cube's random points fall inside the unit ball.
        assert!((700 * 6..1500 * 6).contains(&triangles.len()));
        assert_eq!(triangles.len() % 6, 0);
        for p in &triangles {
            let r = Vec3::from_array(*p).length();
            assert!((99.9..100.1).contains(&r), "{r}");
        }
        assert_eq!(triangles, star_triangles());
    }
}
