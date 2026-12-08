//! Index of emissive sprite overlays for GLES, whose shader compiler struggles with the
//! unrolled uniform lookup. One integer texel per 15-bit base sprite index.

const WIDTH: u32 = 256;
const HEIGHT: u32 = (1 << 15) / WIDTH;
const EXTENT: horizon_vk::Extent3d = horizon_vk::Extent3d {
    width: WIDTH,
    height: HEIGHT,
    depth_or_array_layers: 1,
};

pub(super) struct Lookup {
    texture: horizon_vk::Texture,
    pub(super) view: horizon_vk::TextureView,
    pairs: Vec<[u32; 4]>,
}

impl Lookup {
    pub(super) fn new(device: &horizon_vk::Device) -> Self {
        let texture = device.create_texture(&horizon_vk::TextureDescriptor {
            label: Some("Terrain emissive overlay indices"),
            size: EXTENT,
            mip_level_count: 1,
            sample_count: 1,
            dimension: horizon_vk::TextureDimension::D2,
            format: horizon_vk::TextureFormat::R32Uint,
            usage: horizon_vk::TextureUsages::TEXTURE_BINDING | horizon_vk::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self {
            texture,
            view,
            pairs: Vec::new(),
        }
    }

    pub(super) fn update(&mut self, queue: &horizon_vk::Queue, pairs: &[[u32; 4]]) {
        let pairs = &pairs[..pairs.len().min(crate::native_emissive::MAX)];
        if self.pairs == pairs {
            return;
        }
        self.pairs.clear();
        self.pairs.extend_from_slice(pairs);
        let mut layers = vec![u32::MAX; (WIDTH * HEIGHT) as usize];
        // Reverse the writes so a duplicate takes its first value, just as the shader did.
        for &[base, overlay, ..] in pairs.iter().rev() {
            if let Some(slot) = layers.get_mut(base as usize) {
                *slot = overlay;
            }
        }
        queue.write_texture(
            self.texture.as_image_copy(),
            bytemuck::cast_slice(&layers),
            horizon_vk::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(WIDTH * 4),
                rows_per_image: Some(HEIGHT),
            },
            EXTENT,
        );
    }
}
