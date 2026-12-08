//! HDR emission thresholds (`hdr_stats.wgsl`): for every block sprite, the brightness its
//! pixels must reach to shine in HDR output, measured on the GPU from the sprite's own
//! darkest and brightest opaque pixel when HDR output turns on. Until then (and with HDR
//! off) the texture holds zeros: every pixel of a light source may shine, and hdr.wgsl's
//! tier windows alone decide, as before.

use super::hdr::Masks;

pub struct EmissionStats {
    /// One texel per sprite: x the layer in its array, y the array.
    pub view: horizon_vk::TextureView,
    layout: horizon_vk::BindGroupLayout,
    pipeline: horizon_vk::RenderPipeline,
    params: horizon_vk::Buffer,
}

impl EmissionStats {
    pub fn new(device: &horizon_vk::Device, split: u32, arrays: u32, gl: bool) -> Self {
        let texture = device.create_texture(&horizon_vk::TextureDescriptor {
            label: Some("Horizon HDR emission thresholds"),
            size: horizon_vk::Extent3d {
                width: split,
                height: arrays,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: horizon_vk::TextureDimension::D2,
            format: horizon_vk::TextureFormat::Rgba8Unorm,
            usage: horizon_vk::TextureUsages::TEXTURE_BINDING
                | horizon_vk::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let shader = device.create_shader_module(horizon_vk::ShaderModuleDescriptor {
            label: Some("Horizon HDR emission thresholds"),
            source: horizon_vk::ShaderSource::Wgsl(source(gl)),
        });
        let mut entries: Vec<_> = (0..super::SPRITE_ARRAYS)
            .map(|binding| horizon_vk::BindGroupLayoutEntry {
                binding,
                visibility: horizon_vk::ShaderStages::FRAGMENT,
                ty: horizon_vk::BindingType::Texture {
                    sample_type: horizon_vk::TextureSampleType::Float { filterable: true },
                    view_dimension: horizon_vk::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            })
            .collect();
        entries.push(horizon_vk::BindGroupLayoutEntry {
            binding: super::SPRITE_ARRAYS,
            visibility: horizon_vk::ShaderStages::FRAGMENT,
            ty: horizon_vk::BindingType::Buffer {
                ty: horizon_vk::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        });
        let layout = device.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
            label: Some("Horizon HDR emission thresholds"),
            entries: &entries,
        });
        let pipeline_layout =
            device.create_pipeline_layout(&horizon_vk::PipelineLayoutDescriptor {
                label: Some("Horizon HDR emission thresholds"),
                bind_group_layouts: &[Some(&layout)],
                ..Default::default()
            });
        let pipeline = device.create_render_pipeline(&horizon_vk::RenderPipelineDescriptor {
            label: Some("Horizon HDR emission thresholds"),
            layout: Some(&pipeline_layout),
            vertex: horizon_vk::VertexState {
                module: &shader,
                entry_point: Some("vs_stats"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(horizon_vk::FragmentState {
                module: &shader,
                entry_point: Some("fs_stats"),
                compilation_options: Default::default(),
                targets: &[Some(horizon_vk::ColorTargetState {
                    format: horizon_vk::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: horizon_vk::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let params = device.create_buffer(&horizon_vk::BufferDescriptor {
            label: Some("Horizon HDR emission threshold parameters"),
            size: 16,
            usage: horizon_vk::BufferUsages::UNIFORM | horizon_vk::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            view,
            layout,
            pipeline,
            params,
        }
    }

    /// Measures every sprite of `sprites` (terrain.wgsl's arrays) at `masks`.
    pub fn measure(
        &self,
        device: &horizon_vk::Device,
        queue: &horizon_vk::Queue,
        sprites: &[horizon_vk::TextureView],
        masks: Masks,
    ) {
        let mut params = [0u8; 16];
        params[..4].copy_from_slice(&masks.parts.to_le_bytes());
        params[4..8].copy_from_slice(&masks.whole.to_le_bytes());
        queue.write_buffer(&self.params, 0, &params);
        let mut entries: Vec<_> = sprites
            .iter()
            .enumerate()
            .map(|(binding, view)| horizon_vk::BindGroupEntry {
                binding: binding as u32,
                resource: horizon_vk::BindingResource::TextureView(view),
            })
            .collect();
        entries.push(horizon_vk::BindGroupEntry {
            binding: super::SPRITE_ARRAYS,
            resource: self.params.as_entire_binding(),
        });
        let group = device.create_bind_group(&horizon_vk::BindGroupDescriptor {
            label: Some("Horizon HDR emission thresholds"),
            layout: &self.layout,
            entries: &entries,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&horizon_vk::RenderPassDescriptor {
                label: Some("Horizon HDR emission thresholds"),
                color_attachments: &[Some(horizon_vk::RenderPassColorAttachment {
                    view: &self.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: horizon_vk::Operations {
                        load: horizon_vk::LoadOp::Clear(horizon_vk::Color::TRANSPARENT),
                        store: horizon_vk::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
    }
}

/// Older GLES drivers reject unsigned switch labels emitted by Naga.
/// Conditional texture selection preserves all samples and HDR thresholds.
fn source(gl: bool) -> std::borrow::Cow<'static, str> {
    let original = include_str!("../hdr_stats.wgsl");
    if !gl {
        return std::borrow::Cow::Borrowed(original);
    }
    let start = original
        .find("    switch array {")
        .expect("HDR texture selection");
    let end = start
        + original[start..]
            .find("\n    }")
            .expect("HDR selection end")
        + 6;
    let mut lowered = String::new();
    for i in 0..7 {
        let name = if i == 0 {
            "sprites".into()
        } else {
            format!("sprites_{i}")
        };
        lowered.push_str(&format!(
            "    if array == {i}u {{ return textureLoad({name}, at, layer, 0); }}\n"
        ));
    }
    lowered.push_str("    return textureLoad(sprites_7, at, layer, 0);");
    let mut result = original.to_owned();
    result.replace_range(start..end, &lowered);
    std::borrow::Cow::Owned(result)
}

#[cfg(test)]
mod tests {
    use super::source;

    #[test]
    fn vulkan_is_unchanged_and_gles_hdr_validates() {
        assert_eq!(source(false), include_str!("../hdr_stats.wgsl"));
        assert!(matches!(source(false), std::borrow::Cow::Borrowed(_)));
        let module = naga::front::wgsl::parse_str(&source(true)).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap();
        assert_eq!(module.entry_points.len(), 2);
    }
}
