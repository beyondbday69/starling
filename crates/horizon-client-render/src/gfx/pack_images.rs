//! A shader pack's own images (`image.<name>`) and storage buffers (`bufferObject.<n>`) on the
//! GPU: created at the render size they depend on, kept across frames, images cleared before a
//! frame when the pack asks.

use std::collections::BTreeMap;

use horizon_shaders::{BufferObject, CustomImage, Format, Kind};
use horizon_vk::util::DeviceExt;

pub(super) struct PackImage {
    pub(super) def: CustomImage,
    pub(super) format: horizon_vk::TextureFormat,
    pub(super) dimension: horizon_vk::TextureViewDimension,
    pub(super) view: Option<horizon_vk::TextureView>,
    /// Last frame's contents, for a pass that samples and stores the image (`copied`).
    pub(super) copy: Option<horizon_vk::TextureView>,
    pub(super) copied: bool,
    /// The contents before a compute pass that reads them so (`snapshot`), apart from `copy`,
    /// which a later pass may still sample.
    pub(super) before: Option<horizon_vk::TextureView>,
    pub(super) snapshotted: bool,
    /// The render size the image was made for (relative images follow it).
    made_for: [u32; 2],
}

impl PackImage {
    pub(super) fn reset_history(&mut self) {
        self.view = None;
        self.copy = None;
        self.before = None;
        self.made_for = [0; 2];
    }

    pub(super) fn sample_type(
        &self,
        features: horizon_vk::Features,
    ) -> horizon_vk::TextureSampleType {
        self.format
            .sample_type(None, Some(features))
            .unwrap_or(horizon_vk::TextureSampleType::Float { filterable: false })
    }
}

/// The images `image.*` declares; `packed_float`: this device stores into `Rg11b10Ufloat`
/// (`format`).
pub(super) fn images(defs: Vec<CustomImage>, packed_float: bool) -> Vec<PackImage> {
    defs.into_iter()
        .map(|def| PackImage {
            format: format(def.format, packed_float),
            dimension: if def.is_1d() {
                horizon_vk::TextureViewDimension::D1
            } else if def.is_3d() {
                horizon_vk::TextureViewDimension::D3
            } else {
                horizon_vk::TextureViewDimension::D2
            },
            def,
            view: None,
            copy: None,
            copied: false,
            before: None,
            snapshotted: false,
            made_for: [0; 2],
        })
        .collect()
}

/// The texture dimension a view of `view` needs.
fn texture_dimension(view: horizon_vk::TextureViewDimension) -> horizon_vk::TextureDimension {
    match view {
        horizon_vk::TextureViewDimension::D1 => horizon_vk::TextureDimension::D1,
        horizon_vk::TextureViewDimension::D3 => horizon_vk::TextureDimension::D3,
        _ => horizon_vk::TextureDimension::D2,
    }
}

/// The wgpu format of an image's internal format: a storage format of the same channels.
/// `R11F_G11F_B10F` is itself where the device stores into it (`packed_float`): no alpha, so it
/// reads 1 there, as Iris 1.11.7 read it with a probe pack of ours (#10490); elsewhere an
/// `Rgba16Float` stand-in, which keeps an alpha.
pub(super) fn format(f: Format, packed_float: bool) -> horizon_vk::TextureFormat {
    use horizon_vk::TextureFormat as T;
    let pick = |r, rg, rgba| match f.channels {
        1 => r,
        2 => rg,
        _ => rgba,
    };
    match (f.kind, f.bits) {
        (Kind::Unorm, 10) => T::Rgb10a2Unorm,
        (Kind::Uint, 10) => T::Rgb10a2Uint,
        (Kind::Snorm, 16) => pick(T::R16Snorm, T::Rg16Snorm, T::Rgba16Snorm),
        (Kind::Int, 8) => pick(T::R8Sint, T::Rg8Sint, T::Rgba8Sint),
        (Kind::Int, 16) => pick(T::R16Sint, T::Rg16Sint, T::Rgba16Sint),
        (Kind::Int, _) => pick(T::R32Sint, T::Rg32Sint, T::Rgba32Sint),
        (Kind::Uint, 8) => pick(T::R8Uint, T::Rg8Uint, T::Rgba8Uint),
        (Kind::Uint, 16) => pick(T::R16Uint, T::Rg16Uint, T::Rgba16Uint),
        (Kind::Uint, _) => pick(T::R32Uint, T::Rg32Uint, T::Rgba32Uint),
        (Kind::Float, 32) => pick(T::R32Float, T::Rg32Float, T::Rgba32Float),
        (Kind::Float, 11) if packed_float => T::Rg11b10Ufloat,
        (Kind::Float, _) => pick(T::R16Float, T::Rg16Float, T::Rgba16Float),
        (Kind::Snorm, _) => pick(T::R8Snorm, T::Rg8Snorm, T::Rgba8Snorm),
        (Kind::Unorm, 16) => pick(T::R16Unorm, T::Rg16Unorm, T::Rgba16Unorm),
        (Kind::Unorm, _) => pick(T::R8Unorm, T::Rg8Unorm, T::Rgba8Unorm),
    }
}

/// Whether this device can make `def`: its format's features, and a size in pixels within the
/// device's limits.
pub(super) fn makeable(
    device: &horizon_vk::Device,
    def: &CustomImage,
    packed_float: bool,
) -> Result<(), String> {
    let format = format(def.format, packed_float);
    let missing = format.required_features() - device.features();
    if !missing.is_empty() {
        return Err(format!(
            "{format:?} needs {missing:?}, which this GPU lacks"
        ));
    }
    let limits = device.limits();
    let largest = if def.is_1d() {
        limits.max_texture_dimension_1d
    } else if def.is_3d() {
        limits.max_texture_dimension_3d
    } else {
        limits.max_texture_dimension_2d
    };
    let [width, height, depth] = def.extent([1, 1]);
    let relative = matches!(def.size, horizon_shaders::ImageSize::Relative(_));
    if !relative && width.max(height).max(depth) > largest {
        return Err(format!(
            "{width}x{height}x{depth} is larger than this GPU's {largest}"
        ));
    }
    Ok(())
}

/// Makes the images that are missing or sized for another render size; whether it made any.
pub(super) fn resize_images(
    device: &horizon_vk::Device,
    images: &mut [PackImage],
    size: [u32; 2],
) -> bool {
    let largest = device.limits().max_texture_dimension_2d;
    let mut made = false;
    for image in images {
        let relative = matches!(image.def.size, horizon_shaders::ImageSize::Relative(_));
        if image.view.is_some() && (!relative || image.made_for == size) {
            continue;
        }
        made = true;
        // A relative image larger than the render size stops at the device's limit.
        let [width, height, depth] = image.def.extent(size);
        let [width, height] = [width.min(largest), height.min(largest)];
        let make = |usage| {
            device
                .create_texture(&horizon_vk::TextureDescriptor {
                    label: Some(&image.def.name),
                    size: horizon_vk::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: depth,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: texture_dimension(image.dimension),
                    format: image.format,
                    usage: horizon_vk::TextureUsages::TEXTURE_BINDING | usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        // Atomics on a texture need it made for them (Metal ignores them otherwise).
        let atomic = device
            .features()
            .contains(horizon_vk::Features::TEXTURE_ATOMIC)
            && matches!(
                image.format,
                horizon_vk::TextureFormat::R32Sint | horizon_vk::TextureFormat::R32Uint
            );
        let atomic = if atomic {
            horizon_vk::TextureUsages::STORAGE_ATOMIC
        } else {
            horizon_vk::TextureUsages::empty()
        };
        image.view = Some(make(
            horizon_vk::TextureUsages::STORAGE_BINDING
                | horizon_vk::TextureUsages::COPY_DST
                | horizon_vk::TextureUsages::COPY_SRC
                | atomic,
        ));
        image.copy = image.copied.then(|| {
            make(horizon_vk::TextureUsages::COPY_DST | horizon_vk::TextureUsages::STORAGE_BINDING)
        });
        image.before = image.snapshotted.then(|| {
            make(horizon_vk::TextureUsages::COPY_DST | horizon_vk::TextureUsages::STORAGE_BINDING)
        });
        image.made_for = size;
    }
    made
}

/// The most images a pack may have.
pub(super) const IMAGES: usize = 64;

/// Copies `image` as it is before a compute pass whose loads read it so.
pub(super) fn snapshot(encoder: &mut horizon_vk::CommandEncoder, image: &PackImage) {
    if let (Some(view), Some(before)) = (&image.view, &image.before) {
        encoder.copy_texture_to_texture(
            view.texture().as_image_copy(),
            before.texture().as_image_copy(),
            view.texture().size(),
        );
    }
}

/// Copies the images of `mask` (bit n: image n), which a pass samples and stores, for that pass
/// to sample.
pub(super) fn copy(encoder: &mut horizon_vk::CommandEncoder, images: &[PackImage], mask: u64) {
    for (_, image) in images
        .iter()
        .enumerate()
        .filter(|(k, _)| mask & 1 << k != 0)
    {
        if let (Some(view), Some(copy)) = (&image.view, &image.copy) {
            encoder.copy_texture_to_texture(
                view.texture().as_image_copy(),
                copy.texture().as_image_copy(),
                view.texture().size(),
            );
        }
    }
}

/// Clears the images the pack clears before each frame: with `clear_texture` where the device
/// has it (`clear`), else by copying from `zeros`, a buffer of zeros made large enough.
pub(super) fn clear(
    device: &horizon_vk::Device,
    encoder: &mut horizon_vk::CommandEncoder,
    images: &[PackImage],
    clear: bool,
    zeros: &mut Option<horizon_vk::Buffer>,
) {
    for view in images
        .iter()
        .filter(|i| i.def.clear)
        .filter_map(|i| i.view.as_ref())
    {
        let texture = view.texture();
        if clear {
            encoder.clear_texture(texture, &Default::default());
            continue;
        }
        let size = texture.size();
        let texel = u64::from(texture.format().block_copy_size(None).unwrap_or(4));
        let row = (u64::from(size.width) * texel).next_multiple_of(256);
        // Zeros for a slice of rows at a time, the whole image taken in slices, so a large
        // volume doesn't need a buffer of its size.
        let rows = (ZEROS / row).clamp(1, u64::from(size.height)) as u32;
        let bytes = row * u64::from(rows);
        if zeros.as_ref().is_none_or(|z| z.size() < bytes) {
            // New buffers start zeroed.
            *zeros = Some(device.create_buffer(&horizon_vk::BufferDescriptor {
                label: Some("Shader pack image zeros"),
                size: bytes,
                usage: horizon_vk::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }));
        }
        let Some(buffer) = zeros.as_ref() else {
            continue;
        };
        for z in 0..size.depth_or_array_layers {
            for y in (0..size.height).step_by(rows as usize) {
                let height = rows.min(size.height - y);
                encoder.copy_buffer_to_texture(
                    horizon_vk::TexelCopyBufferInfo {
                        buffer,
                        layout: horizon_vk::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(row as u32),
                            rows_per_image: Some(height),
                        },
                    },
                    horizon_vk::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: horizon_vk::Origin3d { x: 0, y, z },
                        aspect: horizon_vk::TextureAspect::All,
                    },
                    horizon_vk::Extent3d {
                        width: size.width,
                        height,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
    }
}

/// The most bytes of zeros kept to clear images without `CLEAR_TEXTURE`.
const ZEROS: u64 = 4 << 20;

/// What an image no `image.*` gives binds. Iris 1.11.7 runs the program, and its loads read
/// zero, also after it stored into the image (observed with a probe pack). Here it is one texel
/// of the declared format, cleared before every pass that binds it; loads and stores outside
/// that texel are out of bounds (with the same probe pack on Vulkan, the loads read zero).
pub(super) struct StandIn {
    format: horizon_vk::TextureFormat,
    dimension: horizon_vk::TextureViewDimension,
    pub(super) view: horizon_vk::TextureView,
    zeros: horizon_vk::Buffer,
}

impl StandIn {
    /// Zero again, before a pass that binds it.
    pub(super) fn clear(&self, encoder: &mut horizon_vk::CommandEncoder) {
        encoder.copy_buffer_to_texture(
            horizon_vk::TexelCopyBufferInfo {
                buffer: &self.zeros,
                layout: horizon_vk::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: None,
                    rows_per_image: None,
                },
            },
            self.view.texture().as_image_copy(),
            self.view.texture().size(),
        );
    }
}

pub(super) fn reset_stand_ins(device: &horizon_vk::Device, images: &mut Vec<StandIn>) {
    let wanted = images.iter().map(|i| (i.format, i.dimension)).collect();
    *images = stand_ins(device, wanted);
}

/// One stand-in for each format and dimension of `wanted`.
pub(super) fn stand_ins(
    device: &horizon_vk::Device,
    wanted: Vec<(horizon_vk::TextureFormat, horizon_vk::TextureViewDimension)>,
) -> Vec<StandIn> {
    wanted
        .into_iter()
        .map(|(format, dimension)| {
            let atomic = device
                .features()
                .contains(horizon_vk::Features::TEXTURE_ATOMIC)
                && matches!(
                    format,
                    horizon_vk::TextureFormat::R32Sint | horizon_vk::TextureFormat::R32Uint
                );
            let view = device
                .create_texture(&horizon_vk::TextureDescriptor {
                    label: Some("Shader pack image stand-in"),
                    size: horizon_vk::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: texture_dimension(dimension),
                    format,
                    usage: horizon_vk::TextureUsages::STORAGE_BINDING
                        | horizon_vk::TextureUsages::COPY_DST
                        | horizon_vk::TextureUsages::COPY_SRC
                        | if atomic {
                            horizon_vk::TextureUsages::STORAGE_ATOMIC
                        } else {
                            horizon_vk::TextureUsages::empty()
                        },
                    view_formats: &[],
                })
                .create_view(&Default::default());
            // New buffers start zeroed; one texel is at most 16 bytes.
            let zeros = device.create_buffer(&horizon_vk::BufferDescriptor {
                label: Some("Shader pack image stand-in zeros"),
                size: 16,
                usage: horizon_vk::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            StandIn {
                format,
                dimension,
                view,
                zeros,
            }
        })
        .collect()
}

/// The stand-in of this format and dimension.
pub(super) fn stand_in(
    stand_ins: &[StandIn],
    format: horizon_vk::TextureFormat,
    dimension: horizon_vk::TextureViewDimension,
) -> Option<&StandIn> {
    stand_ins
        .iter()
        .find(|s| s.format == format && s.dimension == dimension)
}

/// The pack's storage buffers, bound in set 4.
pub(super) struct Buffers {
    pub(super) layout: horizon_vk::BindGroupLayout,
    objects: BTreeMap<u32, BufferObject>,
    /// The fewest bytes each one's shaders bind it as (`Post::buffer_minimums`).
    minimums: BTreeMap<u32, u64>,
    pub(super) group: Option<horizon_vk::BindGroup>,
    buffers: Vec<horizon_vk::Buffer>,
    made_for: [u32; 2],
}

impl Buffers {
    pub(super) fn reset_history(&mut self) {
        self.group = None;
        self.buffers.clear();
        self.made_for = [0; 2];
    }

    /// The layout of `objects`, bound in `stages`; each buffer is at least its entry in
    /// `minimums` long.
    pub(super) fn new(
        device: &horizon_vk::Device,
        objects: BTreeMap<u32, BufferObject>,
        minimums: BTreeMap<u32, u64>,
        stages: horizon_vk::ShaderStages,
    ) -> Self {
        let entries: Vec<_> = objects
            .keys()
            .map(|&binding| horizon_vk::BindGroupLayoutEntry {
                binding,
                visibility: stages,
                ty: horizon_vk::BindingType::Buffer {
                    ty: horizon_vk::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&horizon_vk::BindGroupLayoutDescriptor {
            label: Some("Shader pack buffers"),
            entries: &entries,
        });
        Self {
            layout,
            objects,
            minimums,
            group: None,
            buffers: Vec::new(),
            made_for: [0; 2],
        }
    }

    /// Makes the buffers (again, when one depends on the render size and it changed): their
    /// contents start zeroed and persist across frames.
    pub(super) fn resize(&mut self, device: &horizon_vk::Device, size: [u32; 2]) {
        let relative = self
            .objects
            .values()
            .any(|o| matches!(o, BufferObject::PerPixel { .. }));
        if self.group.is_some() && (!relative || self.made_for == size) {
            return;
        }
        let limits = device.limits();
        let largest = limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size)
            & !3;
        self.buffers = self
            .objects
            .iter()
            .map(|(binding, o)| {
                let least = self.minimums.get(binding).copied().unwrap_or(0);
                let wanted = buffer_size(o, size, least);
                if wanted > largest {
                    log::warn!(
                        "shader pack: bufferObject.{binding} wants {wanted} bytes, this device \
                         binds at most {largest}"
                    );
                }
                let size = wanted.min(largest);
                // A buffer the pack initializes from a file starts with the file's bytes, the
                // rest of it zero.
                match o.initial_data() {
                    Some(data) => {
                        let mut contents = data.to_vec();
                        contents.resize(size as usize, 0);
                        device.create_buffer_init(&horizon_vk::util::BufferInitDescriptor {
                            label: Some("Shader pack buffer"),
                            contents: &contents,
                            usage: horizon_vk::BufferUsages::STORAGE,
                        })
                    }
                    None => device.create_buffer(&horizon_vk::BufferDescriptor {
                        label: Some("Shader pack buffer"),
                        size,
                        usage: horizon_vk::BufferUsages::STORAGE,
                        mapped_at_creation: false,
                    }),
                }
            })
            .collect();
        let entries: Vec<_> = self
            .objects
            .keys()
            .zip(&self.buffers)
            .map(|(&binding, b)| horizon_vk::BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            })
            .collect();
        self.group = Some(device.create_bind_group(&horizon_vk::BindGroupDescriptor {
            label: Some("Shader pack buffers"),
            layout: &self.layout,
            entries: &entries,
        }));
        self.made_for = size;
    }

    /// Whether the pack declares buffer `binding`.
    pub(super) fn has(&self, binding: u32) -> bool {
        self.objects.contains_key(&binding)
    }
}

/// The bytes a storage buffer is made with for a render size of `render`: what the pack
/// declares, or more when a shader binds it as a larger block (`least`), which wgpu needs where
/// OpenGL binds the smaller buffer; a multiple of 4.
fn buffer_size(object: &BufferObject, render: [u32; 2], least: u64) -> u64 {
    object.size(render).max(least).next_multiple_of(4)
}

/// A debug readback of one of the pack's images (`HORIZON_SHADER_PACK_DUMP=<name>`): every 60
/// frames, how many of its texels are not zero, logged.
pub(super) struct Dump {
    name: String,
    frame: u32,
    pending: Option<(horizon_vk::Buffer, usize, [u32; 3], u32)>,
}

impl Dump {
    pub(super) fn new() -> Option<Self> {
        let name = std::env::var("HORIZON_SHADER_PACK_DUMP").ok()?;
        Some(Self {
            name,
            frame: 0,
            pending: None,
        })
    }

    /// Reads last frame's copy, once its commands ran.
    pub(super) fn read(&mut self, device: &horizon_vk::Device) {
        let Some((buffer, texel, [w, h, d], row)) = self.pending.take() else {
            return;
        };
        buffer
            .slice(..)
            .map_async(horizon_vk::MapMode::Read, |_| {});
        let _ = device.poll(horizon_vk::PollType::Wait {
            submission_index: None,
            timeout: None,
        });
        let Ok(data) = buffer.slice(..).get_mapped_range() else {
            return;
        };
        let (mut set, mut total) = (0usize, 0usize);
        for z in 0..d as usize {
            for y in 0..h as usize {
                let start = (z * h as usize + y) * row as usize;
                for x in 0..w as usize {
                    let at = start + x * texel;
                    total += 1;
                    if data[at..at + texel].iter().any(|&b| b != 0) {
                        set += 1;
                    }
                }
            }
        }
        log::info!(
            "shader pack image {}: {set} of {total} texels set",
            self.name
        );
    }

    /// Copies the image for `read` every 60 frames.
    pub(super) fn copy(
        &mut self,
        device: &horizon_vk::Device,
        encoder: &mut horizon_vk::CommandEncoder,
        images: &[PackImage],
    ) {
        self.frame += 1;
        if !self.frame.is_multiple_of(60) {
            return;
        }
        let Some(image) = images.iter().find(|i| i.def.name == self.name) else {
            return;
        };
        let Some(view) = &image.view else { return };
        let size = view.texture().size();
        let texel = image.format.block_copy_size(None).unwrap_or(4) as usize;
        let row = (size.width as usize * texel).next_multiple_of(256) as u32;
        let buffer = device.create_buffer(&horizon_vk::BufferDescriptor {
            label: Some("Shader pack image dump"),
            size: u64::from(row) * u64::from(size.height) * u64::from(size.depth_or_array_layers),
            usage: horizon_vk::BufferUsages::COPY_DST | horizon_vk::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            view.texture().as_image_copy(),
            horizon_vk::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: horizon_vk::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(size.height),
                },
            },
            size,
        );
        let dims = [size.width, size.height, size.depth_or_array_layers];
        self.pending = Some((buffer, texel, dims, row));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A buffer the pack declares smaller than a shader's block grows to the block (40 bytes
    /// bound as a 48-byte block failed wgpu's validation, #7178); a larger one keeps its size.
    #[test]
    fn a_buffer_is_at_least_its_shaders_block() {
        assert_eq!(buffer_size(&BufferObject::Bytes(40), [1, 1], 48), 48);
        assert_eq!(
            buffer_size(&BufferObject::Bytes(40980), [1, 1], 40992),
            40992
        );
        assert_eq!(buffer_size(&BufferObject::Bytes(100), [1, 1], 48), 100);
        assert_eq!(buffer_size(&BufferObject::Bytes(41), [1, 1], 0), 44);
        let per_pixel = BufferObject::PerPixel {
            bytes: 4,
            scale: [0.5, 0.5],
        };
        assert_eq!(buffer_size(&per_pixel, [10, 10], 64), 100);
        assert_eq!(buffer_size(&per_pixel, [4, 4], 64), 64);
    }
}
