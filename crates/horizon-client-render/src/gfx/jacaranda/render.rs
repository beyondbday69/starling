//! Jacaranda's GPU state: pipelines per material, an image cache and the
//! frame's draw lists in one streamed vertex buffer.

use std::{
    collections::HashMap,
    num::NonZeroU64,
    ops::Range,
    sync::{Arc, Weak},
};

use glam::Mat4;

use super::pipeline::{Depth, Key, Pipelines, Uniform};
use super::{Batch, Filter, Frame, Gui, Image, ImageData, ImageId, Material, Stage, Vertex};
use crate::gfx::{reuse, upload::Uploads};

/// A pass's camera: its projection, depth convention and fog.
#[derive(Clone, Copy)]
pub(crate) struct View {
    pub projection: Mat4,
    pub depth: Depth,
    /// Linear start, linear end, cylindrical start and cylindrical end.
    pub fog: [f32; 4],
    pub fog_color: [f32; 4],
    /// The frame's target holds linear light (an HDR frame), so sRGB texels are
    /// converted on the way out.
    pub linear: bool,
}

impl View {
    pub fn clear(projection: Mat4, depth: Depth, linear: bool) -> Self {
        Self {
            projection,
            depth,
            fog: [f32::MAX; 4],
            fog_color: [0.0; 4],
            linear,
        }
    }

    pub fn with_fog(mut self, fog: [f32; 4]) -> Self {
        self.fog = fog;
        self
    }

    pub fn with_fog_color(mut self, fog_color: [f32; 4]) -> Self {
        self.fog_color = fog_color;
        self
    }

    /// The HUD's pixel space, with `z` passed through as the depth the item it
    /// belongs to wrote (`HudBatch::depth_since`'s 0..1, nearer smaller).
    pub fn gui(size: [u32; 2], scale: f32) -> Self {
        let [w, h] = [size[0] as f32 / scale, size[1] as f32 / scale];
        let projection = Mat4::from_cols_array(&[
            2.0 / w.max(1.0),
            0.0,
            0.0,
            0.0,
            0.0,
            -2.0 / h.max(1.0),
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            -1.0,
            1.0,
            0.0,
            1.0,
        ]);
        Self::clear(projection, Depth::Forward, false)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Target {
    pub view: View,
    /// The depth buffer the target's pass offers, when it has one. The HUD's
    /// GUI draws join a pass with none: a GUI item writes no depth to test
    /// against, so their pipelines carry no depth state either.
    pub depth: Option<Depth>,
    pub format: horizon_vk::TextureFormat,
    /// The HUD's coverage attachment, which the same quads are also drawn on.
    pub alternate: Option<horizon_vk::TextureFormat>,
}

impl Target {
    /// A target whose pass has the depth buffer `view` draws against.
    pub fn tested(view: View, format: horizon_vk::TextureFormat) -> Self {
        Self {
            depth: Some(view.depth),
            view,
            format,
            alternate: None,
        }
    }
}

/// The targets and textures one Jacaranda frame draws into.
#[derive(Clone, Copy)]
pub(crate) struct Inputs<'a> {
    pub world: Target,
    pub hand: Target,
    pub gui: Target,
    pub atlas: &'a horizon_vk::TextureView,
    pub lightmap: &'a horizon_vk::TextureView,
}

#[derive(Default)]
struct Prepared {
    world: Vec<Option<Ready>>,
    order: Vec<u32>,
    hand: Vec<Option<Ready>>,
    gui: Vec<Option<Ready>>,
}

struct Ready {
    vertex: Option<horizon_vk::Buffer>,
    range: Range<u32>,
    keys: [Key; 2],
    images: horizon_vk::BindGroup,
    offset: u32,
}

struct Kept {
    owner: Weak<[Vertex]>,
    buffer: horizon_vk::Buffer,
    frame: u64,
}

struct Texture {
    texture: horizon_vk::Texture,
    view: horizon_vk::TextureView,
    revision: u64,
    frame: u64,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct Bindings {
    image: horizon_vk::TextureView,
    filter: Filter,
    lightmap: horizon_vk::TextureView,
    foil: horizon_vk::TextureView,
}

pub(crate) struct Gpu {
    pipelines: Pipelines,
    made: HashMap<Key, horizon_vk::RenderPipeline>,
    samplers: [horizon_vk::Sampler; 3],
    white: horizon_vk::TextureView,
    band: horizon_vk::TextureView,
    images: HashMap<ImageId, Texture>,
    groups: HashMap<Bindings, horizon_vk::BindGroup>,
    retained: HashMap<usize, Kept>,
    uniforms: horizon_vk::Buffer,
    stride: u64,
    uniform_group: horizon_vk::BindGroup,
    vertices: horizon_vk::Buffer,
    indices: horizon_vk::Buffer,
    quad_capacity: u32,
    bytes: Vec<u8>,
    vertex_data: Vec<Vertex>,
    prepared: Prepared,
    frame: u64,
}

impl Gpu {
    pub fn new(
        device: &horizon_vk::Device,
        kept: &reuse::On<'_>,
        uploads: &mut Uploads,
        encoder: &mut horizon_vk::CommandEncoder,
    ) -> Self {
        let mut make = |size, rgba: &[u8]| {
            let texture = create_texture(device, size);
            upload_texture(uploads, encoder, &texture, rgba);
            texture.create_view(&Default::default())
        };
        let white = make([1, 1], &[255; 4]);
        // `Materials::shimmerBand`: `1 - |s - 0.5| * 2`, squared.
        let band_pixels: Vec<_> = (0..256)
            .flat_map(|i| {
                let k = 1.0 - ((i as f32 + 0.5) / 256.0 - 0.5).abs() * 2.0;
                let gray = (255.0 * k * k).round() as u8;
                [gray, gray, gray, 255]
            })
            .collect();
        let band = make([256, 1], &band_pixels);
        let pipelines = Pipelines::new(kept);
        let stride = (size_of::<Uniform>() as u64).next_multiple_of(u64::from(
            device.limits().min_uniform_buffer_offset_alignment,
        ));
        let uniforms = buffer(
            device,
            "Jacaranda draw uniforms",
            stride,
            horizon_vk::BufferUsages::UNIFORM,
        );
        let uniform_group = uniform_group(device, &pipelines.uniforms, &uniforms);
        let samplers = [Filter::Nearest, Filter::Linear, Filter::RepeatLinear].map(|filter| {
            let sampling = if filter == Filter::Nearest {
                horizon_vk::FilterMode::Nearest
            } else {
                horizon_vk::FilterMode::Linear
            };
            let address = if filter == Filter::RepeatLinear {
                horizon_vk::AddressMode::Repeat
            } else {
                horizon_vk::AddressMode::ClampToEdge
            };
            device.create_sampler(&horizon_vk::SamplerDescriptor {
                label: Some("Jacaranda image sampling"),
                address_mode_u: address,
                address_mode_v: address,
                mag_filter: sampling,
                min_filter: sampling,
                ..Default::default()
            })
        });
        Self {
            pipelines,
            made: HashMap::new(),
            samplers,
            white,
            band,
            images: HashMap::new(),
            groups: HashMap::new(),
            retained: HashMap::new(),
            uniforms,
            stride,
            uniform_group,
            vertices: buffer(
                device,
                "Jacaranda streaming vertices",
                4,
                horizon_vk::BufferUsages::VERTEX,
            ),
            indices: crate::gfx::Renderer::quad_indices(device, 1),
            quad_capacity: 1,
            bytes: Vec::new(),
            vertex_data: Vec::new(),
            prepared: Prepared::default(),
            frame: 0,
        }
    }

    pub fn prepare(
        &mut self,
        device: &horizon_vk::Device,
        kept: &reuse::On<'_>,
        uploads: &mut Uploads,
        encoder: &mut horizon_vk::CommandEncoder,
        frame: &Frame<'_>,
        gui: &Gui,
        inputs: Inputs<'_>,
    ) {
        self.frame = self.frame.wrapping_add(1);
        let frame_number = self.frame;
        self.retained.retain(|_, kept| {
            kept.owner.strong_count() != 0 && frame_number.wrapping_sub(kept.frame) < 120
        });
        for image in frame.images {
            self.upload(device, uploads, encoder, image);
        }
        let mut prepared = std::mem::take(&mut self.prepared);
        self.bytes.clear();
        self.vertex_data.clear();
        let mut max_quads: u32 = 1;
        for (batch, draws, target) in [
            (frame.world, &mut prepared.world, inputs.world),
            (frame.hand, &mut prepared.hand, inputs.hand),
            (Some(&gui.batch), &mut prepared.gui, inputs.gui),
        ] {
            draws.clear();
            let Some(batch) = batch else { continue };
            let depth = target.depth;
            let base = self.vertex_data.len() as u32;
            self.vertex_data.extend_from_slice(&batch.vertices);
            for run in &batch.runs {
                let draw = run.draw;
                let primary = if draw.material == Material::Glint {
                    draw.foil.map_or(draw.image, |f| f.image)
                } else {
                    draw.image
                };
                let Some(image) = self.view(primary, inputs.atlas) else {
                    draws.push(None);
                    continue;
                };
                let foil = match draw.foil {
                    Some(foil) => match self.view(foil.image, inputs.atlas) {
                        Some(view) => view,
                        None => {
                            draws.push(None);
                            continue;
                        }
                    },
                    None => self.white.clone(),
                };
                let keys = [
                    Key {
                        material: draw.material,
                        depth,
                        format: target.format,
                        coverage: false,
                    },
                    Key {
                        material: draw.material,
                        depth,
                        format: target.alternate.unwrap_or(target.format),
                        coverage: target.alternate.is_some(),
                    },
                ];
                for key in keys {
                    if !self.made.contains_key(&key) {
                        let pipeline = self.pipelines.make(device, kept, key);
                        self.made.insert(key, pipeline);
                    }
                }
                let bindings = Bindings {
                    image,
                    filter: draw.filter,
                    lightmap: inputs.lightmap.clone(),
                    foil,
                };
                let samplers = &self.samplers;
                let layout = &self.pipelines.images;
                let images = self
                    .groups
                    .entry(bindings.clone())
                    .or_insert_with(|| {
                        let sampler = &samplers[bindings.filter as usize];
                        let repeat = &samplers[Filter::RepeatLinear as usize];
                        use horizon_vk::BindingResource::{Sampler, TextureView};
                        let res = [
                            TextureView(&bindings.image),
                            Sampler(sampler),
                            TextureView(&bindings.lightmap),
                            TextureView(&bindings.foil),
                            Sampler(repeat),
                        ];
                        let entries =
                            std::array::from_fn::<_, 5, _>(|i| horizon_vk::BindGroupEntry {
                                binding: i as u32,
                                resource: res[i].clone(),
                            });
                        device.create_bind_group(&horizon_vk::BindGroupDescriptor {
                            label: Some("Jacaranda draw textures"),
                            layout,
                            entries: &entries,
                        })
                    })
                    .clone();
                let offset = self.bytes.len();
                self.bytes.resize(offset + self.stride as usize, 0);
                let uniform = Uniform::new(draw, target.view);
                self.bytes[offset..offset + size_of::<Uniform>()]
                    .copy_from_slice(bytemuck::bytes_of(&uniform));
                let (vertex, base) = match &run.retained {
                    Some(vertices) => (Some(self.keep(device, uploads, encoder, vertices)), 0),
                    None => (None, base),
                };
                let range = base + run.vertices.start..base + run.vertices.end;
                max_quads = max_quads.max(range.len() as u32 / 4);
                draws.push(Some(Ready {
                    vertex,
                    range,
                    keys,
                    images,
                    offset: offset as u32,
                }));
            }
        }
        prepared.order.clear();
        if let Some(batch) = frame.world {
            prepared.order.extend(0..batch.runs.len() as u32);
            prepared
                .order
                .sort_by_key(|&i| batch.runs[i as usize].draw.stage);
        }
        self.prepared = prepared;
        if max_quads > self.quad_capacity {
            self.quad_capacity = max_quads.next_power_of_two();
            self.indices = crate::gfx::Renderer::quad_indices(device, self.quad_capacity);
        }
        if self.bytes.len() as u64 > self.uniforms.size() {
            self.uniforms = buffer(
                device,
                "Jacaranda draw uniforms",
                (self.bytes.len() as u64).next_power_of_two(),
                horizon_vk::BufferUsages::UNIFORM,
            );
            self.uniform_group = uniform_group(device, &self.pipelines.uniforms, &self.uniforms);
        }
        let vertices: &[u8] = bytemuck::cast_slice(&self.vertex_data);
        if vertices.len() as u64 > self.vertices.size() {
            self.vertices = buffer(
                device,
                "Jacaranda streaming vertices",
                (vertices.len() as u64).next_power_of_two(),
                horizon_vk::BufferUsages::VERTEX,
            );
        }
        uploads.buffer(encoder, &self.uniforms, 0, &self.bytes);
        uploads.buffer(encoder, &self.vertices, 0, vertices);
        // An image leaving the cache takes the bind groups that sampled it.
        self.images
            .retain(|_, image| frame_number.wrapping_sub(image.frame) < 4);
        let (white, band) = (&self.white, &self.band);
        let images = &self.images;
        self.groups.retain(|bindings, _| {
            let live = |view: &horizon_vk::TextureView| {
                view == inputs.atlas
                    || view == white
                    || view == band
                    || images.values().any(|image| image.view == *view)
            };
            live(&bindings.image) && live(&bindings.foil) && bindings.lightmap == *inputs.lightmap
        });
    }

    fn view(
        &self,
        image: Image,
        atlas: &horizon_vk::TextureView,
    ) -> Option<horizon_vk::TextureView> {
        Some(
            match image {
                Image::White => &self.white,
                Image::EntityAtlas => atlas,
                Image::ShimmerBand => &self.band,
                Image::Owned(id) => &self.images.get(&id)?.view,
            }
            .clone(),
        )
    }

    fn upload(
        &mut self,
        device: &horizon_vk::Device,
        uploads: &mut Uploads,
        encoder: &mut horizon_vk::CommandEncoder,
        data: &ImageData<'_>,
    ) {
        let [w, h] = data.size;
        let limit = device.limits().max_texture_dimension_2d;
        if w == 0
            || h == 0
            || w.max(h) > limit
            || 4 * u64::from(w) * u64::from(h) != data.rgba.len() as u64
        {
            return;
        }
        let frame = self.frame;
        let texture = self.images.entry(data.id).or_insert_with(|| {
            let texture = create_texture(device, data.size);
            let view = texture.create_view(&Default::default());
            Texture {
                texture,
                view,
                revision: data.revision.wrapping_sub(1),
                frame,
            }
        });
        if [texture.texture.width(), texture.texture.height()] != data.size {
            texture.texture = create_texture(device, data.size);
            texture.view = texture.texture.create_view(&Default::default());
            texture.revision = data.revision.wrapping_sub(1);
        }
        if texture.revision != data.revision {
            upload_texture(uploads, encoder, &texture.texture, data.rgba);
            texture.revision = data.revision;
        }
        texture.frame = frame;
    }

    fn keep(
        &mut self,
        device: &horizon_vk::Device,
        uploads: &mut Uploads,
        encoder: &mut horizon_vk::CommandEncoder,
        owner: &Arc<[Vertex]>,
    ) -> horizon_vk::Buffer {
        let id = owner.as_ptr() as usize;
        let frame = self.frame;
        let kept = self.retained.entry(id).or_insert_with(|| {
            let bytes: &[u8] = bytemuck::cast_slice(owner);
            let buffer = buffer(
                device,
                "Jacaranda retained vertices",
                bytes.len() as u64,
                horizon_vk::BufferUsages::VERTEX,
            );
            uploads.buffer(encoder, &buffer, 0, bytes);
            Kept {
                owner: Arc::downgrade(owner),
                buffer,
                frame,
            }
        });
        kept.frame = frame;
        kept.buffer.clone()
    }

    fn draw(
        &self,
        pass: &mut horizon_vk::RenderPass<'_>,
        draws: &[Option<Ready>],
        order: impl Iterator<Item = u32>,
        coverage: bool,
    ) {
        for i in order {
            let Some(draw) = draws.get(i as usize).and_then(Option::as_ref) else {
                continue;
            };
            pass.set_pipeline(&self.made[&draw.keys[usize::from(coverage)]]);
            pass.set_bind_group(0, &self.uniform_group, &[draw.offset]);
            pass.set_bind_group(1, &draw.images, &[]);
            pass.set_index_buffer(self.indices.slice(..), horizon_vk::IndexFormat::Uint32);
            pass.set_vertex_buffer(0, draw.vertex.as_ref().unwrap_or(&self.vertices).slice(..));
            pass.draw_indexed(
                0..(draw.range.len() as u32 / 4 * 6),
                draw.range.start as i32,
                0..1,
            );
        }
    }

    /// The world's draws of the stages `from..to` (`None` for the rest), in
    /// [`Stage`] order.
    pub fn world(
        &self,
        pass: &mut horizon_vk::RenderPass<'_>,
        batch: Option<&Batch>,
        from: Stage,
        to: Option<Stage>,
    ) {
        let Some(batch) = batch else { return };
        let order = &self.prepared.order;
        let first = order.partition_point(|&i| batch.runs[i as usize].draw.stage < from);
        let end = to.map_or(order.len(), |to| {
            order.partition_point(|&i| batch.runs[i as usize].draw.stage < to)
        });
        self.draw(
            pass,
            &self.prepared.world,
            order[first..end].iter().copied(),
            false,
        );
    }

    pub fn hand(&self, pass: &mut horizon_vk::RenderPass<'_>, coverage: bool) {
        self.draw(
            pass,
            &self.prepared.hand,
            0..self.prepared.hand.len() as u32,
            coverage,
        );
    }

    /// The GUI runs of one item, in the item's own depth pass.
    pub fn gui(&self, pass: &mut horizon_vk::RenderPass<'_>, runs: Range<u32>, coverage: bool) {
        self.draw(pass, &self.prepared.gui, runs, coverage);
    }

    /// Forget every image and draw: a resource reload replaces their pixels.
    #[allow(dead_code)]
    pub fn clear(&mut self) {
        self.images.clear();
        self.groups.clear();
        self.retained.clear();
        self.prepared.world.clear();
        self.prepared.hand.clear();
        self.prepared.gui.clear();
        self.prepared.order.clear();
    }
}

fn buffer(
    device: &horizon_vk::Device,
    label: &str,
    size: u64,
    usage: horizon_vk::BufferUsages,
) -> horizon_vk::Buffer {
    device.create_buffer(&horizon_vk::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | horizon_vk::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn uniform_group(
    device: &horizon_vk::Device,
    layout: &horizon_vk::BindGroupLayout,
    buffer: &horizon_vk::Buffer,
) -> horizon_vk::BindGroup {
    device.create_bind_group(&horizon_vk::BindGroupDescriptor {
        label: Some("Jacaranda draw uniforms"),
        layout,
        entries: &[horizon_vk::BindGroupEntry {
            binding: 0,
            resource: horizon_vk::BindingResource::Buffer(horizon_vk::BufferBinding {
                buffer,
                offset: 0,
                size: NonZeroU64::new(size_of::<Uniform>() as u64),
            }),
        }],
    })
}

fn create_texture_descriptor([width, height]: [u32; 2]) -> horizon_vk::TextureDescriptor<'static> {
    horizon_vk::TextureDescriptor {
        label: Some("Jacaranda image"),
        size: horizon_vk::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: horizon_vk::TextureDimension::D2,
        format: horizon_vk::TextureFormat::Rgba8Unorm,
        usage: horizon_vk::TextureUsages::COPY_DST | horizon_vk::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    }
}

fn create_texture(device: &horizon_vk::Device, size: [u32; 2]) -> horizon_vk::Texture {
    device.create_texture(&create_texture_descriptor(size))
}

fn upload_texture(
    uploads: &mut Uploads,
    encoder: &mut horizon_vk::CommandEncoder,
    texture: &horizon_vk::Texture,
    rgba: &[u8],
) {
    uploads.texture(
        encoder,
        texture.as_image_copy(),
        texture.width(),
        texture.height(),
        rgba,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The HUD's pixel space maps the depth an item wrote straight to clip depth,
    /// so an outline drawn at the item's depth tests equal against it.
    #[test]
    fn gui_projection_passes_gui_depth_through() {
        let view = View::gui([854, 480], 2.0);
        let project = |x, y, z| {
            let p = view.projection * glam::Vec4::new(x, y, z, 1.0);
            [p.x / p.w, p.y / p.w, p.z / p.w]
        };
        let origin = project(0.0, 0.0, 0.0);
        assert_eq!(origin, [-1.0, 1.0, 0.0]);
        let far = project(427.0, 240.0, 1.0);
        assert_eq!(far, [0.0, 0.0, 1.0]);
        let quarter = project(427.0, 240.0, 0.25);
        assert_eq!(quarter[2], 0.25);
        assert_eq!(view.depth, Depth::Forward);
    }
}
