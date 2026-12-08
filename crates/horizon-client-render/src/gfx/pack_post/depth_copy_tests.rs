//! A texture-to-texture copy keeps a depth texture's depth, on one layer and on each layer of an
//! array: the copies the pack's depth snapshots (`depthtex1`, `depthtex2`) and `shadowtex1` are
//! made with, here right after a multisampled pass with two colour targets. On OpenGL the copy
//! read nothing until #2400. Original fixture, no pack files.
use super::depth_test::Gpu;
use horizon_vk::{TextureFormat as T, util::DeviceExt};

const SIDE: u32 = 4;

/// Loads texel (1, 1) of a layer of `depth` into red. The depth is bound as unfilterable floats,
/// since naga's GLSL writer can't `textureLoad` a depth texture; `array` picks the array form.
fn sampler_shader(array: bool) -> String {
    let (ty, load) = if array {
        (
            "texture_2d_array<f32>",
            "textureLoad(depth, vec2<i32>(1, 1), layer.index, 0)",
        )
    } else {
        ("texture_2d<f32>", "textureLoad(depth, vec2<i32>(1, 1), 0)")
    };
    format!(
        "@group(0) @binding(0) var depth: {ty};
struct Layer {{ index: i32, pad0: i32, pad1: i32, pad2: i32 }}
@group(0) @binding(1) var<uniform> layer: Layer;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {{
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}}
@fragment fn fs() -> @location(0) vec4<f32> {{
    return vec4<f32>({load}.r, 0.0, 0.0, 1.0);
}}"
    )
}

/// The depth of each layer of `texture` (`Depth32Float`, bindable), in 1/255 steps.
fn read_layers(gpu: &Gpu, texture: &horizon_vk::Texture) -> Vec<u8> {
    let device = &gpu.device;
    let layers = texture.depth_or_array_layers();
    let array = layers > 1;
    let module = device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
        label: None,
        source: horizon_vk::ShaderSource::Wgsl(sampler_shader(array).into()),
    });
    let dimension = if array {
        horizon_vk::TextureViewDimension::D2Array
    } else {
        horizon_vk::TextureViewDimension::D2
    };
    let layout = device.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            horizon_vk::BindGroupLayoutEntry {
                binding: 0,
                visibility: horizon_vk::ShaderStages::FRAGMENT,
                ty: horizon_vk::BindingType::Texture {
                    sample_type: horizon_vk::TextureSampleType::Float { filterable: false },
                    view_dimension: dimension,
                    multisampled: false,
                },
                count: None,
            },
            horizon_vk::BindGroupLayoutEntry {
                binding: 1,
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
    let pipeline_layout = device.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
        label: None,
        layout: Some(&pipeline_layout),
        vertex: horizon_vk::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(horizon_vk::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(T::Rgba8Unorm.into())],
        }),
        multiview_mask: None,
        cache: None,
    });
    let view = texture.create_view(&horizon_vk::TextureViewDescriptor {
        dimension: Some(dimension),
        aspect: horizon_vk::TextureAspect::DepthOnly,
        ..Default::default()
    });
    // One bind group per layer, each with that layer's index.
    let groups: Vec<_> = (0..layers as i32)
        .map(|index| {
            let index = device.create_buffer_init(&horizon_vk::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(&[index, 0, 0, 0]),
                usage: horizon_vk::BufferUsages::UNIFORM,
            });
            device.create_bind_group(&horizon_vk::BindGroupDescriptor {
                label: None,
                layout: &layout,
                entries: &[
                    horizon_vk::BindGroupEntry {
                        binding: 0,
                        resource: horizon_vk::BindingResource::TextureView(&view),
                    },
                    horizon_vk::BindGroupEntry {
                        binding: 1,
                        resource: index.as_entire_binding(),
                    },
                ],
            })
        })
        .collect();
    let target = device.create_texture(&horizon_vk::TextureDescriptor {
        label: None,
        size: horizon_vk::Extent3d {
            width: layers,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: horizon_vk::TextureDimension::D2,
        format: T::Rgba8Unorm,
        usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT | horizon_vk::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target.create_view(&Default::default());
    let read = device.create_buffer(&horizon_vk::BufferDescriptor {
        label: None,
        size: u64::from(horizon_vk::COPY_BYTES_PER_ROW_ALIGNMENT),
        usage: horizon_vk::BufferUsages::COPY_DST | horizon_vk::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
            color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                view: &target_view,
                depth_slice: None,
                resolve_target: None,
                ops: horizon_vk::Operations {
                    load: horizon_vk::LoadOp::Clear(horizon_vk::Color::BLACK),
                    store: horizon_vk::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        // One pixel per layer.
        for (layer, group) in groups.iter().enumerate() {
            pass.set_viewport(layer as f32, 0.0, 1.0, 1.0, 0.0, 1.0);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        horizon_vk::TexelCopyBufferInfo {
            buffer: &read,
            layout: horizon_vk::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(horizon_vk::COPY_BYTES_PER_ROW_ALIGNMENT),
                rows_per_image: None,
            },
        },
        target.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    read.slice(..).map_async(horizon_vk::MapMode::Read, |_| {});
    device
        .poll(horizon_vk::PollType::wait_indefinitely())
        .unwrap();
    let bytes = read.slice(..).get_mapped_range().unwrap();
    (0..layers as usize).map(|i| bytes[i * 4]).collect()
}

/// A pass that clears and stores two 4x-multisampled `Rgba8Unorm` targets, with no resolve.
fn multisampled_targets_pass(
    device: &horizon_vk::Device,
    encoder: &mut horizon_vk::CommandEncoder,
) {
    let views: Vec<_> = (0..2)
        .map(|_| {
            device
                .create_texture(&horizon_vk::TextureDescriptor {
                    label: None,
                    size: horizon_vk::Extent3d {
                        width: SIDE,
                        height: SIDE,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 4,
                    dimension: horizon_vk::TextureDimension::D2,
                    format: T::Rgba8Unorm,
                    usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        })
        .collect();
    let attachments: Vec<_> = views
        .iter()
        .map(|view| {
            Some(horizon_vk::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: horizon_vk::Operations {
                    load: horizon_vk::LoadOp::Clear(horizon_vk::Color::WHITE),
                    store: horizon_vk::StoreOp::Store,
                },
            })
        })
        .collect();
    encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
        color_attachments: &attachments,
        ..Default::default()
    });
}

/// Each layer of a `Depth32Float` texture cleared to its own depth, then copied whole into
/// another after a multisampled two-target pass: the copy reads the same depths as the source.
#[test]
fn a_copied_depth_texture_keeps_its_depth() {
    let _gpu = crate::gfx::test_gpu::lock();
    let Some(gpu) = Gpu::new() else { return };
    let device = &gpu.device;
    for layers in [1, 2] {
        let texture = |usage| {
            device.create_texture(&horizon_vk::TextureDescriptor {
                label: None,
                size: horizon_vk::Extent3d {
                    width: SIDE,
                    height: SIDE,
                    depth_or_array_layers: layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: horizon_vk::TextureDimension::D2,
                format: T::Depth32Float,
                usage: usage | horizon_vk::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let source = texture(
            horizon_vk::TextureUsages::RENDER_ATTACHMENT | horizon_vk::TextureUsages::COPY_SRC,
        );
        let copy = texture(horizon_vk::TextureUsages::COPY_DST);
        let depths: Vec<f32> = (0..layers).map(|l| 0.25 + 0.5 * l as f32).collect();
        let mut encoder = device.create_command_encoder(&Default::default());
        for (layer, &depth) in depths.iter().enumerate() {
            let view = source.create_view(&horizon_vk::TextureViewDescriptor {
                dimension: Some(horizon_vk::TextureViewDimension::D2),
                base_array_layer: layer as u32,
                array_layer_count: Some(1),
                ..Default::default()
            });
            encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
                depth_stencil_attachment: Some(horizon_vk::RenderPassDepthStencilAttachment {
                    view: &view,
                    depth_ops: Some(horizon_vk::Operations {
                        load: horizon_vk::LoadOp::Clear(depth),
                        store: horizon_vk::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
        }
        // A multisampled pass with two colour targets just before: on OpenGL its images stay
        // on the framebuffer the copy borrows until the next pass resets it.
        multisampled_targets_pass(device, &mut encoder);
        encoder.copy_texture_to_texture(
            source.as_image_copy(),
            copy.as_image_copy(),
            source.size(),
        );
        gpu.queue.submit([encoder.finish()]);
        let expected: Vec<u8> = depths.iter().map(|d| (d * 255.0).round() as u8).collect();
        let near = |got: &[u8]| got.iter().zip(&expected).all(|(&g, &e)| g.abs_diff(e) <= 1);
        let direct = read_layers(&gpu, &source);
        assert!(
            near(&direct),
            "{layers} layers: source {direct:?}, expected {expected:?}"
        );
        let copied = read_layers(&gpu, &copy);
        assert!(
            near(&copied),
            "{layers} layers: copy {copied:?}, expected {expected:?}"
        );
    }
}
