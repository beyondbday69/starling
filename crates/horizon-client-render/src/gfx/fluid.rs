//! Sorted still-fluid material: ordinary back culling, alpha blend and color/depth writes.
pub(super) const SAMPLER: horizon_vk::SamplerDescriptor<'static> = horizon_vk::SamplerDescriptor {
    label: Some("Still fluid (nearest texels, linear mipmaps)"),
    address_mode_u: horizon_vk::AddressMode::ClampToEdge,
    address_mode_v: horizon_vk::AddressMode::ClampToEdge,
    address_mode_w: horizon_vk::AddressMode::ClampToEdge,
    mag_filter: horizon_vk::FilterMode::Nearest,
    min_filter: horizon_vk::FilterMode::Nearest,
    mipmap_filter: horizon_vk::MipmapFilterMode::Linear,
    lod_min_clamp: 0.0,
    lod_max_clamp: 32.0,
    compare: None,
    anisotropy_clamp: 1,
    border_color: None,
};

pub(super) fn pipeline(
    device: &horizon_vk::Device,
    layout: Option<&horizon_vk::PipelineLayout>,
    shader: &horizon_vk::ShaderModule,
    format: horizon_vk::TextureFormat,
    constants: &[(&str, f64)],
) -> horizon_vk::RenderPipeline {
    let attributes = horizon_vk::vertex_attr_array![0=>Float32x3,1=>Float32x2,2=>Uint32,3=>Unorm8x4,4=>Uint8x4,5=>Snorm8x4,6=>Float32x2];
    device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
        label: Some("Still fluid"),
        layout,
        vertex: horizon_vk::VertexState {
            module: shader,
            entry_point: Some("vs_native_fluid"),
            compilation_options: horizon_vk::PipelineCompilationOptions {
                constants,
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
            entry_point: Some("fs_native_fluid"),
            compilation_options: horizon_vk::PipelineCompilationOptions {
                constants,
                ..Default::default()
            },
            targets: &[Some(horizon_vk::ColorTargetState {
                format,
                blend: Some(horizon_vk::BlendState::ALPHA_BLENDING),
                write_mask: horizon_vk::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
