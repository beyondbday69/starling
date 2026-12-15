//! Convenience utilities matching `wgpu::util`: `DeviceExt`, `StagingBelt`,
//! `DownloadBuffer`, and `TextureBlitter`.

use std::borrow::Cow;
use std::num::NonZeroU64;
use std::sync::Arc;

use parking_lot::Mutex;

use crate::backend::{Device, Queue};
use crate::commands::CommandEncoder;
use crate::resources::{BindGroupLayout, Buffer, BufferAsyncError, Sampler, Texture, TextureView};
use crate::shader::RenderPipeline;
use crate::types::{
    AddressMode, BindGroupDescriptor, BindGroupEntry, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, BufferDescriptor, BufferUsages,
    ColorTargetState, ColorWrites, CommandEncoderDescriptor, Extent3d, FilterMode, FragmentState,
    LoadOp, Operations, Origin3d, PipelineLayoutDescriptor, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipelineDescriptor, SamplerBindingType, SamplerDescriptor,
    ShaderModuleDescriptor, ShaderSource, ShaderStages, StoreOp, TexelCopyBufferInfo,
    TexelCopyBufferLayout, TexelCopyTextureInfo, TextureAspect, TextureDescriptor, TextureFormat,
    TextureSampleType, TextureUsages, TextureViewDimension, VertexState,
};

pub struct BufferInitDescriptor<'a> {
    pub label: Option<&'a str>,
    pub contents: &'a [u8],
    pub usage: BufferUsages,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextureDataOrder {
    #[default]
    LayerMajor,
    MipMajor,
}

pub trait DeviceExt {
    fn create_buffer_init(&self, desc: &BufferInitDescriptor<'_>) -> Buffer;

    fn create_texture_with_data(
        &self,
        queue: &Queue,
        desc: &TextureDescriptor<'_>,
        order: TextureDataOrder,
        data: &[u8],
    ) -> Texture;
}

impl DeviceExt for Device {
    fn create_buffer_init(&self, desc: &BufferInitDescriptor<'_>) -> Buffer {
        if desc
            .usage
            .intersects(BufferUsages::MAP_READ | BufferUsages::MAP_WRITE)
        {
            let buf = self.create_buffer(&BufferDescriptor {
                label: desc.label,
                size: desc.contents.len() as u64,
                usage: desc.usage,
                mapped_at_creation: true,
            });
            if !desc.contents.is_empty()
                && let Some(ptr) = buf.inner.mapped_ptr
            {
                unsafe {
                    std::ptr::copy_nonoverlapping(desc.contents.as_ptr(), ptr, desc.contents.len())
                };
                buf.unmap();
            }
            return buf;
        }
        let buf = self.create_buffer(&BufferDescriptor {
            label: desc.label,
            size: desc.contents.len() as u64,
            usage: desc.usage | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if !desc.contents.is_empty() {
            let staging = self.create_buffer(&BufferDescriptor {
                label: Some("create_buffer_init staging"),
                size: desc.contents.len() as u64,
                usage: BufferUsages::COPY_SRC | BufferUsages::MAP_WRITE,
                mapped_at_creation: true,
            });
            if let Some(ptr) = staging.inner.mapped_ptr {
                unsafe {
                    std::ptr::copy_nonoverlapping(desc.contents.as_ptr(), ptr, desc.contents.len());
                }
                staging.unmap();
            }
            self.inner.submit_one_shot(|cmd| {
                let region = ash::vk::BufferCopy {
                    src_offset: 0,
                    dst_offset: 0,
                    size: desc.contents.len() as u64,
                };
                unsafe {
                    self.inner.raw.cmd_copy_buffer(
                        cmd,
                        staging.inner.raw,
                        buf.inner.raw,
                        &[region],
                    );
                }
            });
        }
        buf
    }

    fn create_texture_with_data(
        &self,
        queue: &Queue,
        desc: &TextureDescriptor<'_>,
        order: TextureDataOrder,
        data: &[u8],
    ) -> Texture {
        let tex = self.create_texture(&TextureDescriptor {
            usage: desc.usage | TextureUsages::COPY_DST,
            ..*desc
        });
        if data.is_empty() {
            return tex;
        }
        let bpp = desc.format.block_copy_size(None).unwrap_or(4);
        let staging = self.create_buffer(&BufferDescriptor {
            label: Some("create_texture_with_data staging"),
            size: data.len() as u64,
            usage: BufferUsages::COPY_SRC | BufferUsages::MAP_WRITE,
            mapped_at_creation: true,
        });
        if let Some(ptr) = staging.inner.mapped_ptr {
            unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len()) };
            staging.unmap();
        }
        let mut enc = self.create_command_encoder(&CommandEncoderDescriptor { label: None });
        let mips = desc.mip_level_count.max(1);
        let layers = match desc.dimension {
            crate::types::TextureDimension::D3 => 1,
            _ => desc.size.depth_or_array_layers.max(1),
        };
        let depth_per_layer = match desc.dimension {
            crate::types::TextureDimension::D3 => desc.size.depth_or_array_layers.max(1),
            _ => 1,
        };
        let mut offset = 0u64;
        match order {
            TextureDataOrder::LayerMajor => {
                for layer in 0..layers {
                    for mip in 0..mips {
                        let w = (desc.size.width >> mip).max(1);
                        let h = (desc.size.height >> mip).max(1);
                        let d = (depth_per_layer >> mip).max(1);
                        let slice_bytes =
                            u64::from(w) * u64::from(h) * u64::from(d) * u64::from(bpp);
                        if offset + slice_bytes > data.len() as u64 {
                            break;
                        }
                        enc.copy_buffer_to_texture(
                            TexelCopyBufferInfo {
                                buffer: &staging,
                                layout: TexelCopyBufferLayout {
                                    offset,
                                    bytes_per_row: Some(w * bpp),
                                    rows_per_image: Some(h),
                                },
                            },
                            TexelCopyTextureInfo {
                                texture: &tex,
                                mip_level: mip,
                                origin: Origin3d {
                                    x: 0,
                                    y: 0,
                                    z: layer,
                                },
                                aspect: TextureAspect::All,
                            },
                            Extent3d {
                                width: w,
                                height: h,
                                depth_or_array_layers: d,
                            },
                        );
                        offset += slice_bytes;
                    }
                }
            }
            TextureDataOrder::MipMajor => {
                for mip in 0..mips {
                    let w = (desc.size.width >> mip).max(1);
                    let h = (desc.size.height >> mip).max(1);
                    let d = (depth_per_layer >> mip).max(1);
                    for layer in 0..layers {
                        let slice_bytes =
                            u64::from(w) * u64::from(h) * u64::from(d) * u64::from(bpp);
                        if offset + slice_bytes > data.len() as u64 {
                            break;
                        }
                        enc.copy_buffer_to_texture(
                            TexelCopyBufferInfo {
                                buffer: &staging,
                                layout: TexelCopyBufferLayout {
                                    offset,
                                    bytes_per_row: Some(w * bpp),
                                    rows_per_image: Some(h),
                                },
                            },
                            TexelCopyTextureInfo {
                                texture: &tex,
                                mip_level: mip,
                                origin: Origin3d {
                                    x: 0,
                                    y: 0,
                                    z: layer,
                                },
                                aspect: TextureAspect::All,
                            },
                            Extent3d {
                                width: w,
                                height: h,
                                depth_or_array_layers: d,
                            },
                        );
                        offset += slice_bytes;
                    }
                }
            }
        }
        queue.submit([enc.finish()]);
        tex
    }
}

/// Reusable staging buffer chunk for per-frame `StagingBelt::allocate` / `write_buffer` uploads.
struct Chunk {
    buffer: Buffer,
    size: u64,
    offset: u64,
}

struct RecallGuard {
    chunks: Vec<Chunk>,
    free: Arc<Mutex<Vec<Chunk>>>,
}

impl Drop for RecallGuard {
    fn drop(&mut self) {
        let mut free = self.free.lock();
        for mut c in self.chunks.drain(..) {
            c.offset = 0;
            free.push(c);
        }
    }
}

/// Reusable belt of mapped staging chunks, recording copies into frame `CommandEncoder`s.
pub struct StagingBelt {
    device: Device,
    chunk_size: u64,
    active: Vec<Chunk>,
    free: Arc<Mutex<Vec<Chunk>>>,
    pending_recall: Vec<Chunk>,
}

impl std::fmt::Debug for StagingBelt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StagingBelt")
            .field("active_chunks", &self.active.len())
            .field("closed_chunks", &self.pending_recall.len())
            .field("free_chunks", &self.free.lock().len())
            .finish()
    }
}

impl StagingBelt {
    pub fn new(device: Device, chunk_size: u64) -> Self {
        Self {
            device,
            chunk_size: chunk_size.max(256),
            active: Vec::new(),
            free: Arc::new(Mutex::new(Vec::new())),
            pending_recall: Vec::new(),
        }
    }

    pub fn allocate(
        &mut self,
        size: NonZeroU64,
        alignment: NonZeroU64,
    ) -> crate::resources::BufferSlice<'_> {
        let req = size.get();
        let align = alignment.get().max(1);
        let found = self.active.iter().position(|c| {
            let aligned = c.offset.next_multiple_of(align);
            aligned + req <= c.size
        });
        let idx = if let Some(i) = found {
            i
        } else if let Some(mut c) = {
            let mut free = self.free.lock();
            free.iter()
                .position(|c| c.size >= req)
                .map(|i| free.swap_remove(i))
        } {
            c.offset = 0;
            self.active.push(c);
            self.active.len() - 1
        } else {
            let cap = req.max(self.chunk_size);
            let buffer = self.device.create_buffer(&BufferDescriptor {
                label: Some("StagingBelt chunk"),
                size: cap,
                usage: BufferUsages::MAP_WRITE | BufferUsages::COPY_SRC,
                mapped_at_creation: true,
            });
            self.active.push(Chunk {
                buffer,
                size: cap,
                offset: 0,
            });
            self.active.len() - 1
        };
        let chunk = &mut self.active[idx];
        let start = chunk.offset.next_multiple_of(align);
        chunk.offset = start + req;
        chunk.buffer.slice(start..start + req)
    }

    pub fn write_buffer<'a>(
        &'a mut self,
        encoder: &mut CommandEncoder,
        target: &Buffer,
        destination_offset: u64,
        size: NonZeroU64,
    ) -> crate::resources::BufferViewMut<'a> {
        let align = NonZeroU64::new(4).expect("non-zero");
        let chunk_idx = self.find_or_alloc_idx(size.get(), align.get());
        let chunk = &mut self.active[chunk_idx];
        let start = chunk.offset.next_multiple_of(align.get());
        let end = start + size.get();
        chunk.offset = end;
        encoder.copy_buffer_to_buffer(&chunk.buffer, start, target, destination_offset, size.get());
        chunk
            .buffer
            .slice(start..end)
            .get_mapped_range_mut()
            .expect("staging belt chunk mapped")
    }

    fn find_or_alloc_idx(&mut self, req: u64, align: u64) -> usize {
        if let Some(i) = self
            .active
            .iter()
            .position(|c| c.offset.next_multiple_of(align) + req <= c.size)
        {
            return i;
        }
        if let Some(mut c) = {
            let mut free = self.free.lock();
            free.iter()
                .position(|c| c.size >= req)
                .map(|i| free.swap_remove(i))
        } {
            c.offset = 0;
            self.active.push(c);
            return self.active.len() - 1;
        }
        let cap = req.max(self.chunk_size);
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: Some("StagingBelt chunk"),
            size: cap,
            usage: BufferUsages::MAP_WRITE | BufferUsages::COPY_SRC,
            mapped_at_creation: true,
        });
        self.active.push(Chunk {
            buffer,
            size: cap,
            offset: 0,
        });
        self.active.len() - 1
    }

    pub fn finish(&mut self) {
        self.pending_recall.append(&mut self.active);
    }

    /// Marks active staging chunks finished and returns them to the belt once `encoder`'s GPU
    /// submission completes.
    pub fn finish_and_recall_on_submit(&mut self, encoder: &CommandEncoder) {
        if self.active.is_empty() {
            return;
        }
        let chunks = std::mem::take(&mut self.active);
        encoder.push_deferred_keep_alive(Box::new(RecallGuard {
            chunks,
            free: Arc::clone(&self.free),
        }));
    }

    pub fn recall(&mut self) {
        let mut free = self.free.lock();
        for mut c in self.pending_recall.drain(..) {
            c.offset = 0;
            free.push(c);
        }
    }
}

/// Owned mapped buffer returned asynchronously by [`DownloadBuffer::read_buffer`].
pub struct DownloadBuffer {
    buffer: Buffer,
}

impl DownloadBuffer {
    pub fn read_buffer(
        device: &Device,
        queue: &Queue,
        slice: &crate::resources::BufferSlice<'_>,
        callback: impl FnOnce(Result<DownloadBuffer, BufferAsyncError>) + Send + 'static,
    ) {
        let len = slice.size;
        let staging = device.create_buffer(&BufferDescriptor {
            label: Some("DownloadBuffer staging"),
            size: len,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&CommandEncoderDescriptor { label: None });
        enc.copy_buffer_to_buffer(slice.buffer, slice.offset, &staging, 0, len);
        queue.submit([enc.finish()]);
        device.inner.enqueue_map_callback(Box::new(move || {
            callback(Ok(DownloadBuffer { buffer: staging }));
        }));
    }
}

impl std::ops::Deref for DownloadBuffer {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        let view = self
            .buffer
            .get_mapped_range(..)
            .expect("DownloadBuffer mapped");
        // Keep data accessible via leaked/raw slice bounded by self lifetime via helper? Wait:
        // DownloadBuffer owns `self.buffer` which has persistent `mapped_ptr`!
        let len = view.len();
        let ptr = view.as_ptr();
        // SAFETY: `self.buffer` keeps `Allocation` mapped until `DownloadBuffer` drops.
        unsafe { std::slice::from_raw_parts(ptr, len) }
    }
}

/// Full-screen textured quad helper matching `wgpu::util::TextureBlitter`.
pub struct TextureBlitter {
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
    sampler: Sampler,
    cached: Mutex<Option<(TextureView, crate::resources::BindGroup)>>,
}

const BLITTER_WGSL: &str = r#"
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    let uv = vec2<f32>(f32((idx << 1u) & 2u), f32(idx & 2u));
    var out: VsOut;
    out.pos = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    out.uv = uv;
    return out;
}

@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return textureSample(src_tex, src_samp, in.uv);
}
"#;

impl TextureBlitter {
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        let shader = device.create_shader_module(&ShaderModuleDescriptor {
            label: Some("horizon-vk TextureBlitter"),
            source: ShaderSource::Wgsl(Cow::Borrowed(BLITTER_WGSL)),
        });
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("TextureBlitter layout"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipe_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("TextureBlitter pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("TextureBlitter pipeline"),
            layout: Some(&pipe_layout),
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("TextureBlitter sampler"),
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipeline,
            layout,
            sampler,
            cached: Mutex::new(None),
        }
    }

    pub fn copy(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        source: &TextureView,
        target: &TextureView,
    ) {
        let mut cache = self.cached.lock();
        let bg = if let Some((v, group)) = cache.as_ref()
            && v == source
        {
            group.clone()
        } else {
            let group = device.create_bind_group(&BindGroupDescriptor {
                label: Some("TextureBlitter bind group"),
                layout: &self.layout,
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: BindingResource::TextureView(source),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
            *cache = Some((source.clone(), group.clone()));
            group
        };
        drop(cache);
        let attachments = [Some(RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(crate::types::Color::TRANSPARENT),
                store: StoreOp::Store,
            },
        })];
        let mut rp = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("TextureBlitter"),
            color_attachments: &attachments,
            ..Default::default()
        });
        rp.set_pipeline(&self.pipeline);
        rp.set_bind_group(0, Some(&bg), &[]);
        rp.draw(0..3, 0..1);
    }
}
