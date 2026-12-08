//! On-demand GUI pictures. The atlas keeps weak references; only a frame and
//! the renderer keep decoded pixels/textures alive, so leaving the screen frees both.
use super::*;
use std::sync::{
    Weak,
    atomic::{AtomicU64, Ordering},
};

pub struct Picture {
    pub(super) id: u64,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) pixels: Vec<u8>,
    pub(super) flags: TextureFlags,
}

#[derive(Default)]
pub(super) struct Cache {
    roots: Vec<crate::resource_source::ResourceSource>,
    entries: HashMap<String, Option<Weak<Picture>>>,
}

impl Cache {
    pub(super) fn new(
        root: &crate::resource_source::ResourceSource,
        defaults: &crate::resource_source::ResourceSource,
    ) -> Self {
        Self {
            roots: vec![root.clone(), defaults.clone()],
            entries: HashMap::new(),
        }
    }
    fn get(&mut self, name: &str) -> Option<Arc<Picture>> {
        if let Some(cached) = self.entries.get(name) {
            let weak = cached.as_ref()?;
            if let Some(image) = weak.upgrade() {
                return Some(image);
            }
        }
        let image = self
            .roots
            .iter()
            .find_map(|root| {
                let path = crate::atlas_sources::texture_resource(name, "textures");
                let image = decode_resource(root, &path).ok()?;
                let flags = root
                    .read_to_string(&format!("{path}.mcmeta"))
                    .ok()
                    .as_deref()
                    .and_then(TextureFlags::from_mcmeta)
                    .unwrap_or_default();
                Some((image, flags))
            })
            .map(|((width, height, pixels), flags)| {
                static NEXT: AtomicU64 = AtomicU64::new(1);
                Arc::new(Picture {
                    id: NEXT.fetch_add(1, Ordering::Relaxed),
                    width,
                    height,
                    pixels,
                    flags,
                })
            });
        self.entries
            .insert(name.into(), image.as_ref().map(Arc::downgrade));
        image
    }
}

impl HudBatch {
    /// Draw a full GUI picture at its exact place in the HUD's ordered runs.
    pub fn picture(
        &mut self,
        atlas: &HudAtlas,
        name: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        tint: u32,
    ) {
        let Some(picture) = atlas.pictures.lock().unwrap().get(name) else {
            return;
        };
        let start = self.vertices.len();
        self.rect_uv(
            x,
            y,
            w,
            h,
            Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: picture.width,
                h: picture.height,
            },
            tint,
        );
        self.blend_since(start, Blend::Picture(picture.id));
        if !self.pictures.iter().any(|p| p.id == picture.id) {
            self.pictures.push(picture);
        }
    }
}

impl HudRenderer {
    pub(super) fn draw_picture(
        &self,
        pass: &mut horizon_vk::RenderPass<'_>,
        id: u64,
        range: std::ops::Range<u32>,
        coverage: bool,
    ) {
        if let Some((_, group)) = self.pictures.get(&id) {
            pass.set_bind_group(0, group, &[]);
            pass.set_pipeline(self.pipeline.get(coverage));
            pass.draw(range, 0..1);
            pass.set_bind_group(0, &self.group, &[]);
        }
    }

    pub(super) fn prepare_pictures(
        &mut self,
        device: &horizon_vk::Device,
        uploads: &mut crate::gfx::upload::Uploads,
        encoder: &mut horizon_vk::CommandEncoder,
        batch: &HudBatch,
    ) {
        self.pictures
            .retain(|id, _| batch.pictures.iter().any(|p| p.id == *id));
        for picture in &batch.pictures {
            if picture.width > device.limits().max_texture_dimension_2d
                || picture.height > device.limits().max_texture_dimension_2d
            {
                continue;
            }
            self.pictures.entry(picture.id).or_insert_with(|| {
                let texture = device.create_texture(&horizon_vk::TextureDescriptor {
                    label: Some("GUI picture"),
                    size: horizon_vk::Extent3d {
                        width: picture.width,
                        height: picture.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: horizon_vk::TextureDimension::D2,
                    format: horizon_vk::TextureFormat::Rgba8Unorm,
                    usage: horizon_vk::TextureUsages::TEXTURE_BINDING
                        | horizon_vk::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                uploads.texture(
                    encoder,
                    texture.as_image_copy(),
                    picture.width,
                    picture.height,
                    &picture.pixels,
                );
                let view = texture.create_view(&Default::default());
                let filter = if picture.flags.blur {
                    horizon_vk::FilterMode::Linear
                } else {
                    horizon_vk::FilterMode::Nearest
                };
                let address = if picture.flags.clamp {
                    horizon_vk::AddressMode::ClampToEdge
                } else {
                    horizon_vk::AddressMode::Repeat
                };
                let sampler = device.create_sampler(&horizon_vk::SamplerDescriptor {
                    mag_filter: filter,
                    min_filter: filter,
                    address_mode_u: address,
                    address_mode_v: address,
                    ..Default::default()
                });
                let group = device.create_bind_group(&horizon_vk::BindGroupDescriptor {
                    label: Some("GUI picture"),
                    layout: &self.layout,
                    entries: &[
                        horizon_vk::BindGroupEntry {
                            binding: 0,
                            resource: self.uniform.as_entire_binding(),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 1,
                            resource: horizon_vk::BindingResource::TextureView(&view),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 2,
                            resource: horizon_vk::BindingResource::Sampler(&sampler),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 3,
                            resource: horizon_vk::BindingResource::TextureView(&self.atlas_view),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 4,
                            resource: horizon_vk::BindingResource::Sampler(&sampler),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 5,
                            resource: horizon_vk::BindingResource::Sampler(&sampler),
                        },
                        horizon_vk::BindGroupEntry {
                            binding: 6,
                            resource: horizon_vk::BindingResource::TextureView(&self.atlas_view),
                        },
                    ],
                });
                (picture.clone(), group)
            });
        }
    }
}

#[cfg(test)]
mod tests;
