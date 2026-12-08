//! Original GPU probe of a pack's `ftransform()`, in gbuffers and shadow programs.

use horizon_vk::util::DeviceExt;

/// Iris 1.11.7's `ftransform()` read back with a probe pack of ours (#8464) has the bits of
/// `gl_ProjectionMatrix * (gl_ModelViewMatrix * gl_Vertex)` at every vertex our probes read: the
/// model-view matrix first, then the projection, not their product matrix. These matrices tell
/// the two apart (one rounding against two): the model-view matrix takes 16777 from x, so the
/// vertex at 16777.25 comes out at exactly 0.25, and a third of that is one rounding; the product
/// matrix holds a third of 16777 rounded to a float, which leaves an error near 1e-4 after the
/// subtraction.
#[test]
#[ignore = "daily"]
fn ftransform_applies_the_model_view_matrix_before_the_projection() {
    let _gpu = crate::gfx::test_gpu::lock();
    let instance = crate::gfx::test_gpu::instance();
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let third = 1.0f32 / 3.0;
    let model_view = glam::Mat4::from_translation(glam::Vec3::new(-16777.0, 2.0, 0.0));
    let projection = glam::Mat4::from_scale(glam::Vec3::new(third, 0.5, 1.0));
    let vertices = [[16777.25f32, 1.0, -3.0], [16778.0, -2.0, 5.0]];
    // `0.25 * third` and `1.0 * third` are exact products: one rounding of each.
    let expected = [[0.25 * third, 1.5, -3.0, 1.0], [third, 0.0, 5.0, 1.0]];
    let mut failures = Vec::new();
    for shadow in [false, true] {
        let got = ftransform(&device, &queue, model_view, projection, &vertices, shadow);
        for ((v, want), got) in vertices.iter().zip(&expected).zip(&got) {
            if got.map(f32::to_bits) != want.map(f32::to_bits) {
                failures.push(format!("{v:?}, shadow={shadow}: {got:?} != {want:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `ftransform()` of each of `vertices` in a gbuffers program (or a shadow program, with the
/// matrices as the shadow camera's), read back from a point per vertex as float bits.
fn ftransform(
    device: &horizon_vk::Device,
    queue: &horizon_vk::Queue,
    model_view: glam::Mat4,
    projection: glam::Mat4,
    vertices: &[[f32; 3]],
    shadow: bool,
) -> Vec<[f32; 4]> {
    let pp = |code: &str| horizon_shaders::Preprocessed {
        code: code.to_owned(),
        ..Default::default()
    };
    let vertex = pp(&format!(
        "varying vec4 probe;\nvoid main() {{\n    probe = ftransform();\n    \
         gl_Position = vec4((float(gl_VertexID) + 0.5) * {} - 1.0, 0.0, 0.0, 1.0);\n}}",
        2.0 / vertices.len() as f32,
    ));
    // An integer target keeps the float bits on any adapter.
    let fragment = pp(
        "varying vec4 probe;\nlayout(location = 0) out uvec4 bits;\n\
         void main() { bits = floatBitsToUint(probe); }",
    );
    let inputs = horizon_shaders::GbuffersInputs {
        declarations: "layout(location = 0) in vec3 hz_v_pos;".into(),
        body: "    hz_Vertex = vec4(hz_v_pos, 1.0);\n    hz_Color = vec4(1.0);\n".into(),
        ..Default::default()
    };
    let program = if shadow {
        horizon_shaders::translate_shadow(&vertex, &fragment, &inputs)
    } else {
        horizon_shaders::translate_gbuffers(
            &vertex,
            &fragment,
            horizon_shaders::Target::Buffers,
            &inputs,
        )
    }
    .unwrap();
    let prefix = if shadow { "shadow" } else { "gbuffer" };
    let mut block = program.interface.initial_values.clone();
    block.resize(program.interface.uniform_size.max(16) as usize, 0);
    for (name, matrix) in [("ModelView", model_view), ("Projection", projection)] {
        let name = format!("{prefix}{name}");
        let at = (program.interface.uniforms.iter())
            .find(|u| u.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
            .offset as usize;
        block[at..at + 64].copy_from_slice(bytemuck::cast_slice(&matrix.to_cols_array()));
    }
    let uniform = device.create_buffer_init(&horizon_vk::util::BufferInitDescriptor {
        label: None,
        contents: &block,
        usage: horizon_vk::BufferUsages::UNIFORM,
    });
    let data = device.create_buffer_init(&horizon_vk::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(vertices),
        usage: horizon_vk::BufferUsages::VERTEX,
    });
    let group_layout = device.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
        label: None,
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
        label: None,
        layout: &group_layout,
        entries: &[horizon_vk::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    });
    let layout = device.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&group_layout)],
        ..Default::default()
    });
    let module = |module| {
        device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
            label: None,
            source: horizon_vk::ShaderSource::Naga(std::borrow::Cow::Owned(module)),
        })
    };
    let vs = module(program.vertex);
    let fs = module(program.fragment);
    let pipeline = device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
        label: None,
        layout: Some(&layout),
        vertex: horizon_vk::VertexState {
            module: &vs,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            buffers: &[Some(horizon_vk::VertexBufferLayout {
                array_stride: 12,
                step_mode: horizon_vk::VertexStepMode::Vertex,
                attributes: &horizon_vk::vertex_attr_array![0 => Float32x3],
            })],
        },
        primitive: horizon_vk::PrimitiveState {
            topology: horizon_vk::PrimitiveTopology::PointList,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(horizon_vk::FragmentState {
            module: &fs,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            targets: &[Some(horizon_vk::ColorTargetState {
                format: horizon_vk::TextureFormat::Rgba32Uint,
                blend: None,
                write_mask: horizon_vk::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let output = device.create_texture(&horizon_vk::TextureDescriptor {
        label: None,
        size: horizon_vk::Extent3d {
            width: vertices.len() as u32,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: horizon_vk::TextureDimension::D2,
        format: horizon_vk::TextureFormat::Rgba32Uint,
        usage: horizon_vk::TextureUsages::RENDER_ATTACHMENT | horizon_vk::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let read = device.create_buffer(&horizon_vk::BufferDescriptor {
        label: None,
        size: vertices.len() as u64 * 16,
        usage: horizon_vk::BufferUsages::MAP_READ | horizon_vk::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let view = output.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: horizon_vk::Operations {
                    load: horizon_vk::LoadOp::Clear(horizon_vk::Color::TRANSPARENT),
                    store: horizon_vk::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.set_vertex_buffer(0, data.slice(..));
        pass.draw(0..vertices.len() as u32, 0..1);
    }
    encoder.copy_texture_to_buffer(
        output.as_image_copy(),
        horizon_vk::TexelCopyBufferInfo {
            buffer: &read,
            layout: horizon_vk::TexelCopyBufferLayout::default(),
        },
        output.size(),
    );
    queue.submit([encoder.finish()]);
    read.slice(..).map_async(horizon_vk::MapMode::Read, |_| {});
    device
        .poll(horizon_vk::PollType::wait_indefinitely())
        .unwrap();
    let mapped = read.slice(..).get_mapped_range().unwrap();
    bytemuck::cast_slice::<u8, [f32; 4]>(&mapped).to_vec()
}
