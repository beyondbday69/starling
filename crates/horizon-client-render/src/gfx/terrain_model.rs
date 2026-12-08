//! Opaque/cutout terrain-sheet native models, with ordinary culling and depth writes.
pub(super) fn pipelines(
    device: &horizon_vk::Device,
    layout: Option<&horizon_vk::PipelineLayout>,
    shader: &horizon_vk::ShaderModule,
    format: horizon_vk::TextureFormat,
    sprite_constants: &[(&str, f64)],
) -> [horizon_vk::RenderPipeline; 3] {
    std::array::from_fn(|i| {
        let mut constants = sprite_constants.to_vec();
        constants.push((
            "HDR_WRITE_LIGHT",
            f64::from(u8::from(format == super::LINEAR_FRAME)),
        ));
        constants.push(("NATIVE_MODEL_ALPHA_CUTOFF", [0.0, 0.1, 0.5][i]));
        // The ordinary Vertex ABI is unchanged. This material's private payload uses
        // normal's four bytes for a float z, and glint UV for float normal x/y.
        let attributes = horizon_vk::vertex_attr_array![0=>Float32x3,1=>Float32x2,2=>Uint32,3=>Unorm8x4,4=>Uint8x4,5=>Uint32,6=>Float32x2];
        device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
            label: Some(
                [
                    "Native model solid",
                    "Native model cutout",
                    "Native model cutout mipmapped",
                ][i],
            ),
            layout,
            vertex: horizon_vk::VertexState {
                module: shader,
                entry_point: Some("vs_native_model"),
                compilation_options: horizon_vk::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
                buffers: &[Some(horizon_vk::VertexBufferLayout {
                    array_stride: std::mem::size_of::<super::Vertex>() as u64,
                    step_mode: horizon_vk::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            primitive: horizon_vk::PrimitiveState {
                cull_mode: Some(horizon_vk::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(horizon_vk::DepthStencilState {
                format: horizon_vk::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(horizon_vk::CompareFunction::GreaterEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(horizon_vk::FragmentState {
                module: shader,
                entry_point: Some("fs_native_model"),
                compilation_options: horizon_vk::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
                targets: &[Some(horizon_vk::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: horizon_vk::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    })
}
