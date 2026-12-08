// Copyright (c) 2026 Ludovic Marie and the Horizon contributors.
// SPDX-License-Identifier: MIT
// Adapted from Vasysik/horizon-android; see THIRD_PARTY_NOTICES.md and LICENSE.
//! What only Adreno on Android's Vulkan takes: the GPU Vasysik's Android fork measured these
//! paths on (an Adreno 710). Every other GPU keeps the usual pipelines and draw order, but for the
//! sky after solid terrain, which every GPU behind Android's Vulkan takes (`late_sky::wanted`).

/// Adreno on Android's Vulkan.
pub(super) fn adreno_vulkan(info: &horizon_vk::AdapterInfo) -> bool {
    cfg!(target_os = "android")
        && info.backend == horizon_vk::Backend::Vulkan
        && info.name.contains("Adreno")
}

/// What these paths' pipelines of terrain.wgsl share. Unlike `Renderer::new`'s own, they may fail:
/// the frame then keeps the usual pipeline.
pub(super) struct TerrainModule<'a> {
    pub kept: &'a super::reuse::On<'a>,
    pub shader: &'a horizon_vk::ShaderModule,
    pub format: horizon_vk::TextureFormat,
    /// For both stages.
    pub constants: &'a [(&'a str, f64)],
}

impl TerrainModule<'_> {
    /// A pipeline testing depth, as `pipeline_in` in `Renderer::new` builds one.
    #[allow(clippy::too_many_arguments)]
    pub fn pipeline(
        &self,
        layout: &horizon_vk::PipelineLayout,
        label: &str,
        vertex: &str,
        fragment: &str,
        buffers: &[Option<horizon_vk::VertexBufferLayout<'_>>],
        cull: Option<horizon_vk::Face>,
        depth_write: bool,
        blend: Option<horizon_vk::BlendState>,
    ) -> Option<horizon_vk::RenderPipeline> {
        let options = || horizon_vk::PipelineCompilationOptions {
            constants: self.constants,
            ..Default::default()
        };
        self.kept
            .try_create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: horizon_vk::VertexState {
                    module: self.shader,
                    entry_point: Some(vertex),
                    compilation_options: options(),
                    buffers,
                },
                primitive: horizon_vk::PrimitiveState {
                    topology: horizon_vk::PrimitiveTopology::TriangleList,
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(horizon_vk::DepthStencilState {
                    format: horizon_vk::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(horizon_vk::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(horizon_vk::FragmentState {
                    module: self.shader,
                    entry_point: Some(fragment),
                    compilation_options: options(),
                    targets: &[Some(horizon_vk::ColorTargetState {
                        format: self.format,
                        blend,
                        write_mask: horizon_vk::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
    }
}

#[cfg(test)]
mod tests {
    #[cfg(not(target_os = "android"))]
    #[test]
    fn no_gpu_takes_these_paths_off_android() {
        let info = horizon_vk::AdapterInfo {
            name: "Adreno (TM) 710".into(),
            vendor: 0,
            device: 0,
            device_type: horizon_vk::DeviceType::IntegratedGpu,
            device_pci_bus_id: String::new(),
            driver: String::new(),
            driver_info: String::new(),
            backend: horizon_vk::Backend::Vulkan,
            subgroup_min_size: 0,
            subgroup_max_size: 0,
            transient_saves_memory: None,
            limit_bucket: None,
        };
        assert!(!super::adreno_vulkan(&info));
    }
}
