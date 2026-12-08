//! Original synthetic rendering controls for ordinary uniform initial values.
use horizon_client_render::gfx::pack_uniforms::Value;
use horizon_shaders::{Origin, Preprocessed, Target, translate_composite};
use horizon_vk::util::DeviceExt;

fn source(code: &str) -> Preprocessed {
    Preprocessed {
        code: code.into(),
        files: vec!["original-render.glsl".into()],
        lines: code
            .lines()
            .enumerate()
            .map(|(i, _)| Origin {
                file: 0,
                line: i as u32 + 1,
            })
            .collect(),
        version: Some((430, None)),
        ..Default::default()
    }
}

#[test]
#[ignore = "requires a host GPU; run with --ignored --nocapture"]
fn authored_defaults_render_and_runtime_values_override_including_zero() {
    let program = translate_composite(
        &source("void main() { gl_Position = ftransform(); }"),
        &source("uniform float gain = 0.375; uniform mat3 basis = mat3(2.0); uniform mat4 transform = mat4(1.0); uniform vec3 tint = vec3(0.125,0.25,0.5); uniform float points[2] = float[](0.0625,0.125); uniform int mode = 3; uniform bool enabled = true; out vec4 color; void main() { color = vec4(gain * basis[0][0] * transform[2][2], tint.g + points[1], float(mode), enabled ? 1.0 : 0.0); }"),
        Target::Buffers,
    ).unwrap();
    let instance = horizon_vk::Instance::new(
        horizon_vk::InstanceDescriptor::new_without_display_handle().with_env(),
    );
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .expect("GPU adapter required; missing adapter is not a pass");
    eprintln!("Uniform defaults GPU: {:?}", adapter.get_info());
    assert_ne!(adapter.get_info().device_type, horizon_vk::DeviceType::Cpu);
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let vertex = device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
        label: None,
        source: horizon_vk::ShaderSource::Naga(std::borrow::Cow::Owned(program.vertex)),
    });
    let fragment = device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
        label: None,
        source: horizon_vk::ShaderSource::Naga(std::borrow::Cow::Owned(program.fragment)),
    });
    let pipeline = device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: horizon_vk::VertexState {
            module: &vertex,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: horizon_vk::PrimitiveState {
            topology: horizon_vk::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(horizon_vk::FragmentState {
            module: &fragment,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            targets: &[Some(horizon_vk::ColorTargetState {
                format: horizon_vk::TextureFormat::Rgba32Float,
                blend: None,
                write_mask: horizon_vk::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let target = device.create_texture(&horizon_vk::TextureDescriptor {
        label: None,
        size: horizon_vk::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: horizon_vk::TextureDimension::D2,
        format: horizon_vk::TextureFormat::Rgba32Float,
        usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT | horizon_vk::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let readback = device.create_buffer(&horizon_vk::BufferDescriptor {
        label: None,
        size: 256,
        usage: horizon_vk::BufferUsages::COPY_DST | horizon_vk::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for (name, zero_buffer, overrides, expected) in [
        ("authored defaults", false, vec![], [0.75, 0.375, 3.0, 1.0]),
        (
            "runtime precedence",
            false,
            vec![
                ("gain", Value::F([0.125; 16])),
                ("transform", Value::F([0.5; 16])),
                ("mode", Value::I([7, 0, 0])),
                ("enabled", Value::I([0; 3])),
            ],
            [0.125, 0.375, 7.0, 0.0],
        ),
        (
            "runtime explicit zero",
            false,
            vec![("gain", Value::F([0.; 16])), ("mode", Value::I([0; 3]))],
            [0.0, 0.375, 0.0, 1.0],
        ),
        ("zero upload negative control", true, vec![], [0.; 4]),
    ] {
        let mut bytes = if zero_buffer {
            vec![0; program.interface.uniform_size as usize]
        } else {
            program.interface.initial_values.clone()
        };
        for (name, value) in overrides {
            let uniform = program
                .interface
                .uniforms
                .iter()
                .find(|u| u.name == name)
                .unwrap();
            value.write(&uniform.ty, &mut bytes, uniform.offset as usize);
        }
        let buffer = device.create_buffer_init(&horizon_vk::util::BufferInitDescriptor {
            label: Some(name),
            contents: &bytes,
            usage: horizon_vk::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&horizon_vk::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[horizon_vk::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let view = target.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: horizon_vk::Operations {
                        load: horizon_vk::LoadOp::Clear(horizon_vk::Color::TRANSPARENT),
                        store: horizon_vk::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..4, 0..1);
        }
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            horizon_vk::TexelCopyBufferInfo {
                buffer: &readback,
                layout: horizon_vk::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: Some(1),
                },
            },
            horizon_vk::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        readback
            .slice(..)
            .map_async(horizon_vk::MapMode::Read, |r| r.unwrap());
        device
            .poll(horizon_vk::PollType::wait_indefinitely())
            .unwrap();
        {
            let mapped = readback.slice(..).get_mapped_range().unwrap();
            let actual: &[f32] = bytemuck::cast_slice(&mapped[..16]);
            eprintln!("{name}: {actual:?}");
            assert_eq!(actual, expected, "{name}");
        }
        readback.unmap();
    }
}
