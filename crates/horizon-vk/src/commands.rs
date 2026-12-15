//! Command recording (`CommandEncoder`, `RenderPass`, `ComputePass`, `CommandBuffer`) with
//! automatic Vulkan layout barriers and GPU resource lifetime tracking.

use std::any::Any;
use std::marker::PhantomData;
use std::ops::Range;
use std::ptr::NonNull;
use std::sync::Arc;

use ash::vk;

use crate::backend::DeviceInner;
use crate::resources::{
    BindGroup, Buffer, BufferSlice, QuerySet, Texture, TextureInner, TextureView, Tlas,
    aspect_flags,
};
use crate::shader::{ComputePipeline, RenderPipeline};
use crate::types::{
    AccelerationStructureGeometryFlags, BlasBuildEntry, CommandEncoderDescriptor,
    ComputePassDescriptor, Extent3d, ImageSubresourceRange, IndexFormat, LoadOp, QueryType,
    RenderPassDescriptor, StoreOp, TexelCopyBufferInfo, TexelCopyTextureInfo,
};

pub(crate) type KeepAlive = Box<dyn Any + Send + Sync>;

pub(crate) fn image_barrier(
    device: &DeviceInner,
    cmd: vk::CommandBuffer,
    tex: &Arc<TextureInner>,
    new_layout: vk::ImageLayout,
    aspect: vk::ImageAspectFlags,
    base_mip: u32,
    level_count: u32,
    base_layer: u32,
    layer_count: u32,
) {
    let mut current = tex.layout.lock();
    let old_layout = *current;
    if old_layout == new_layout && new_layout != vk::ImageLayout::GENERAL {
        return;
    }
    let (src_stage, src_access) = layout_sync(old_layout);
    let (dst_stage, dst_access) = layout_sync(new_layout);
    let barrier = vk::ImageMemoryBarrier::default()
        .old_layout(old_layout)
        .new_layout(new_layout)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .image(tex.raw)
        .subresource_range(vk::ImageSubresourceRange {
            aspect_mask: aspect,
            base_mip_level: base_mip,
            level_count,
            base_array_layer: base_layer,
            layer_count,
        })
        .src_access_mask(src_access)
        .dst_access_mask(dst_access);
    unsafe {
        device.raw.cmd_pipeline_barrier(
            cmd,
            src_stage,
            dst_stage,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[barrier],
        );
    }
    *current = new_layout;
}

pub(crate) fn ensure_image_layout(
    device: &DeviceInner,
    cmd: vk::CommandBuffer,
    tex: &Arc<TextureInner>,
    new_layout: vk::ImageLayout,
    aspect: vk::ImageAspectFlags,
) {
    image_barrier(
        device,
        cmd,
        tex,
        new_layout,
        aspect,
        0,
        tex.mip_level_count,
        0,
        tex.size.depth_or_array_layers,
    );
}

fn layout_sync(layout: vk::ImageLayout) -> (vk::PipelineStageFlags, vk::AccessFlags) {
    match layout {
        vk::ImageLayout::UNDEFINED => (
            vk::PipelineStageFlags::TOP_OF_PIPE,
            vk::AccessFlags::empty(),
        ),
        vk::ImageLayout::TRANSFER_DST_OPTIMAL => (
            vk::PipelineStageFlags::TRANSFER,
            vk::AccessFlags::TRANSFER_WRITE,
        ),
        vk::ImageLayout::TRANSFER_SRC_OPTIMAL => (
            vk::PipelineStageFlags::TRANSFER,
            vk::AccessFlags::TRANSFER_READ,
        ),
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL => (
            vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
            vk::AccessFlags::COLOR_ATTACHMENT_READ | vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
        ),
        vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL => (
            vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS
                | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
            vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_READ
                | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
        ),
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL => (
            vk::PipelineStageFlags::VERTEX_SHADER
                | vk::PipelineStageFlags::FRAGMENT_SHADER
                | vk::PipelineStageFlags::COMPUTE_SHADER,
            vk::AccessFlags::SHADER_READ,
        ),
        vk::ImageLayout::GENERAL => (
            vk::PipelineStageFlags::ALL_COMMANDS,
            vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE,
        ),
        vk::ImageLayout::PRESENT_SRC_KHR => (
            vk::PipelineStageFlags::BOTTOM_OF_PIPE,
            vk::AccessFlags::empty(),
        ),
        _ => (
            vk::PipelineStageFlags::ALL_COMMANDS,
            vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE,
        ),
    }
}

pub struct CommandBuffer {
    pub(crate) device: Arc<DeviceInner>,
    pub(crate) pool: vk::CommandPool,
    pub(crate) raw: vk::CommandBuffer,
    pub(crate) keep_alive: Vec<KeepAlive>,
    pub(crate) _present_textures: Vec<Arc<TextureInner>>,
}

// SAFETY: CommandBuffer is single-owner and submitted exclusively via Queue::submit.
unsafe impl Send for CommandBuffer {}
unsafe impl Sync for CommandBuffer {}

impl Drop for CommandBuffer {
    fn drop(&mut self) {
        self.keep_alive.clear();
        if self.pool != vk::CommandPool::null() {
            self.device.recycle_command_pool(self.pool);
        }
    }
}

pub struct CommandEncoder {
    pub(crate) device: Arc<DeviceInner>,
    pub(crate) pool: vk::CommandPool,
    pub(crate) raw: vk::CommandBuffer,
    pub(crate) keep_alive: Vec<KeepAlive>,
    pub(crate) deferred_keep_alive: parking_lot::Mutex<Vec<KeepAlive>>,
    pub(crate) present_textures: Vec<Arc<TextureInner>>,
}

// SAFETY: Recorded sequentially on one thread and sent on finish().
unsafe impl Send for CommandEncoder {}

impl Drop for CommandEncoder {
    fn drop(&mut self) {
        if self.pool != vk::CommandPool::null() {
            let _ = unsafe { self.device.raw.end_command_buffer(self.raw) };
            self.device.recycle_command_pool(self.pool);
        }
    }
}

impl CommandEncoder {
    pub(crate) fn new(device: Arc<DeviceInner>, _desc: &CommandEncoderDescriptor<'_>) -> Self {
        let (pool, raw) = device.allocate_command_buffer();
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        if raw != vk::CommandBuffer::null() {
            let _ = unsafe { device.raw.begin_command_buffer(raw, &begin) };
        }
        Self {
            device,
            pool,
            raw,
            keep_alive: Vec::new(),
            deferred_keep_alive: parking_lot::Mutex::new(Vec::new()),
            present_textures: Vec::new(),
        }
    }

    pub(crate) fn push_deferred_keep_alive(&self, guard: KeepAlive) {
        self.deferred_keep_alive.lock().push(guard);
    }

    pub fn finish(mut self) -> CommandBuffer {
        for tex in &self.present_textures {
            ensure_image_layout(
                &self.device,
                self.raw,
                tex,
                vk::ImageLayout::PRESENT_SRC_KHR,
                vk::ImageAspectFlags::COLOR,
            );
        }
        if self.raw != vk::CommandBuffer::null() {
            let _ = unsafe { self.device.raw.end_command_buffer(self.raw) };
        }
        let pool = std::mem::replace(&mut self.pool, vk::CommandPool::null());
        let raw = std::mem::replace(&mut self.raw, vk::CommandBuffer::null());
        let mut keep_alive = std::mem::take(&mut self.keep_alive);
        keep_alive.append(&mut self.deferred_keep_alive.lock());
        let present_textures = std::mem::take(&mut self.present_textures);
        CommandBuffer {
            device: self.device.clone(),
            pool,
            raw,
            keep_alive,
            _present_textures: present_textures,
        }
    }

    pub fn begin_render_pass<'a>(&'a mut self, desc: &RenderPassDescriptor<'_>) -> RenderPass<'a> {
        let mut color_views = Vec::with_capacity(desc.color_attachments.len());
        let mut width = 0u32;
        let mut height = 0u32;
        for maybe in desc.color_attachments {
            match maybe {
                Some(att) => {
                    let tex = &att.view.inner.texture;
                    width = width.max(tex.width());
                    height = height.max(tex.height());
                    if !tex.inner.owns_image {
                        self.present_textures.push(tex.inner.clone());
                    }
                    color_views.push(Some(OwnedColorAttachment {
                        view: att.view.clone(),
                        ops: att.ops,
                    }));
                }
                None => color_views.push(None),
            }
        }
        let depth_view = desc.depth_stencil_attachment.as_ref().map(|ds| {
            let tex = &ds.view.inner.texture;
            width = width.max(tex.width());
            height = height.max(tex.height());
            OwnedDepthAttachment {
                view: ds.view.clone(),
                depth_ops: ds.depth_ops,
            }
        });
        let timestamp_begin = desc.timestamp_writes.as_ref().and_then(|t| {
            t.beginning_of_pass_write_index
                .map(|i| (t.query_set.clone(), i))
        });
        let timestamp_end = desc
            .timestamp_writes
            .as_ref()
            .and_then(|t| t.end_of_pass_write_index.map(|i| (t.query_set.clone(), i)));

        RenderPass {
            encoder: NonNull::from(self),
            _marker: PhantomData,
            width: width.max(1),
            height: height.max(1),
            color_attachments: color_views,
            depth_attachment: depth_view,
            timestamp_begin,
            timestamp_end,
            ops: Vec::new(),
        }
    }

    pub fn begin_compute_pass<'a>(
        &'a mut self,
        desc: &ComputePassDescriptor<'_>,
    ) -> ComputePass<'a> {
        let timestamp_begin = desc.timestamp_writes.as_ref().and_then(|t| {
            t.beginning_of_pass_write_index
                .map(|i| (t.query_set.clone(), i))
        });
        let timestamp_end = desc
            .timestamp_writes
            .as_ref()
            .and_then(|t| t.end_of_pass_write_index.map(|i| (t.query_set.clone(), i)));
        if let Some((qs, idx)) = &timestamp_begin {
            unsafe {
                self.device
                    .raw
                    .cmd_reset_query_pool(self.raw, qs.inner.raw, *idx, 1);
                self.device.raw.cmd_write_timestamp(
                    self.raw,
                    vk::PipelineStageFlags::TOP_OF_PIPE,
                    qs.inner.raw,
                    *idx,
                );
            }
            self.keep_alive.push(Box::new(qs.clone()));
        }
        ComputePass {
            encoder: self,
            current_layout: vk::PipelineLayout::null(),
            current_remap: Vec::new(),
            bound_groups: std::array::from_fn(|_| None),
            timestamp_end,
        }
    }

    pub fn copy_buffer_to_buffer(
        &mut self,
        source: &Buffer,
        source_offset: u64,
        destination: &Buffer,
        destination_offset: u64,
        copy_size: u64,
    ) {
        if copy_size == 0 || self.raw == vk::CommandBuffer::null() {
            return;
        }
        self.keep_alive.push(Box::new(source.clone()));
        self.keep_alive.push(Box::new(destination.clone()));
        let region = vk::BufferCopy {
            src_offset: source_offset,
            dst_offset: destination_offset,
            size: copy_size,
        };
        unsafe {
            self.device.raw.cmd_copy_buffer(
                self.raw,
                source.inner.raw,
                destination.inner.raw,
                &[region],
            );
        }
    }

    pub fn copy_buffer_to_texture(
        &mut self,
        source: TexelCopyBufferInfo<'_>,
        destination: TexelCopyTextureInfo<'_>,
        copy_size: Extent3d,
    ) {
        if self.raw == vk::CommandBuffer::null() {
            return;
        }
        self.keep_alive.push(Box::new(source.buffer.clone()));
        self.keep_alive.push(Box::new(destination.texture.clone()));
        let aspect = aspect_flags(destination.texture.format(), destination.aspect);
        ensure_image_layout(
            &self.device,
            self.raw,
            &destination.texture.inner,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            aspect,
        );
        let bpp = destination
            .texture
            .format()
            .block_copy_size(Some(destination.aspect))
            .unwrap_or(4);
        let row_len = source.layout.bytes_per_row.map_or(0, |b| b / bpp);
        let img_height = source.layout.rows_per_image.unwrap_or(0);
        let is_2d_array = destination.texture.dimension() == crate::types::TextureDimension::D2;
        let region = vk::BufferImageCopy {
            buffer_offset: source.layout.offset,
            buffer_row_length: row_len,
            buffer_image_height: img_height,
            image_subresource: vk::ImageSubresourceLayers {
                aspect_mask: aspect,
                mip_level: destination.mip_level,
                base_array_layer: if is_2d_array { destination.origin.z } else { 0 },
                layer_count: if is_2d_array {
                    copy_size.depth_or_array_layers
                } else {
                    1
                },
            },
            image_offset: vk::Offset3D {
                x: destination.origin.x as i32,
                y: destination.origin.y as i32,
                z: if is_2d_array {
                    0
                } else {
                    destination.origin.z as i32
                },
            },
            image_extent: vk::Extent3D {
                width: copy_size.width,
                height: copy_size.height,
                depth: if is_2d_array {
                    1
                } else {
                    copy_size.depth_or_array_layers
                },
            },
        };
        unsafe {
            self.device.raw.cmd_copy_buffer_to_image(
                self.raw,
                source.buffer.inner.raw,
                destination.texture.inner.raw,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[region],
            );
        }
    }

    pub fn copy_texture_to_buffer(
        &mut self,
        source: TexelCopyTextureInfo<'_>,
        destination: TexelCopyBufferInfo<'_>,
        copy_size: Extent3d,
    ) {
        if self.raw == vk::CommandBuffer::null() {
            return;
        }
        self.keep_alive.push(Box::new(source.texture.clone()));
        self.keep_alive.push(Box::new(destination.buffer.clone()));
        let aspect = aspect_flags(source.texture.format(), source.aspect);
        ensure_image_layout(
            &self.device,
            self.raw,
            &source.texture.inner,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            aspect,
        );
        let bpp = source
            .texture
            .format()
            .block_copy_size(Some(source.aspect))
            .unwrap_or(4);
        let row_len = destination.layout.bytes_per_row.map_or(0, |b| b / bpp);
        let img_height = destination.layout.rows_per_image.unwrap_or(0);
        let is_2d_array = source.texture.dimension() == crate::types::TextureDimension::D2;
        let region = vk::BufferImageCopy {
            buffer_offset: destination.layout.offset,
            buffer_row_length: row_len,
            buffer_image_height: img_height,
            image_subresource: vk::ImageSubresourceLayers {
                aspect_mask: aspect,
                mip_level: source.mip_level,
                base_array_layer: if is_2d_array { source.origin.z } else { 0 },
                layer_count: if is_2d_array {
                    copy_size.depth_or_array_layers
                } else {
                    1
                },
            },
            image_offset: vk::Offset3D {
                x: source.origin.x as i32,
                y: source.origin.y as i32,
                z: if is_2d_array {
                    0
                } else {
                    source.origin.z as i32
                },
            },
            image_extent: vk::Extent3D {
                width: copy_size.width,
                height: copy_size.height,
                depth: if is_2d_array {
                    1
                } else {
                    copy_size.depth_or_array_layers
                },
            },
        };
        unsafe {
            self.device.raw.cmd_copy_image_to_buffer(
                self.raw,
                source.texture.inner.raw,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                destination.buffer.inner.raw,
                &[region],
            );
        }
    }

    pub fn copy_texture_to_texture(
        &mut self,
        source: TexelCopyTextureInfo<'_>,
        destination: TexelCopyTextureInfo<'_>,
        copy_size: Extent3d,
    ) {
        if self.raw == vk::CommandBuffer::null() {
            return;
        }
        self.keep_alive.push(Box::new(source.texture.clone()));
        self.keep_alive.push(Box::new(destination.texture.clone()));
        let src_aspect = aspect_flags(source.texture.format(), source.aspect);
        let dst_aspect = aspect_flags(destination.texture.format(), destination.aspect);
        ensure_image_layout(
            &self.device,
            self.raw,
            &source.texture.inner,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            src_aspect,
        );
        ensure_image_layout(
            &self.device,
            self.raw,
            &destination.texture.inner,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            dst_aspect,
        );
        let is_2d_src = source.texture.dimension() == crate::types::TextureDimension::D2;
        let is_2d_dst = destination.texture.dimension() == crate::types::TextureDimension::D2;
        let region = vk::ImageCopy {
            src_subresource: vk::ImageSubresourceLayers {
                aspect_mask: src_aspect,
                mip_level: source.mip_level,
                base_array_layer: if is_2d_src { source.origin.z } else { 0 },
                layer_count: if is_2d_src {
                    copy_size.depth_or_array_layers
                } else {
                    1
                },
            },
            src_offset: vk::Offset3D {
                x: source.origin.x as i32,
                y: source.origin.y as i32,
                z: if is_2d_src { 0 } else { source.origin.z as i32 },
            },
            dst_subresource: vk::ImageSubresourceLayers {
                aspect_mask: dst_aspect,
                mip_level: destination.mip_level,
                base_array_layer: if is_2d_dst { destination.origin.z } else { 0 },
                layer_count: if is_2d_dst {
                    copy_size.depth_or_array_layers
                } else {
                    1
                },
            },
            dst_offset: vk::Offset3D {
                x: destination.origin.x as i32,
                y: destination.origin.y as i32,
                z: if is_2d_dst {
                    0
                } else {
                    destination.origin.z as i32
                },
            },
            extent: vk::Extent3D {
                width: copy_size.width,
                height: copy_size.height,
                depth: if is_2d_src && is_2d_dst {
                    1
                } else {
                    copy_size.depth_or_array_layers
                },
            },
        };
        unsafe {
            self.device.raw.cmd_copy_image(
                self.raw,
                source.texture.inner.raw,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                destination.texture.inner.raw,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[region],
            );
        }
    }

    pub fn clear_buffer(&mut self, buffer: &Buffer, offset: u64, size: Option<u64>) {
        if self.raw == vk::CommandBuffer::null() {
            return;
        }
        self.keep_alive.push(Box::new(buffer.clone()));
        let len = size.unwrap_or(vk::WHOLE_SIZE);
        unsafe {
            self.device
                .raw
                .cmd_fill_buffer(self.raw, buffer.inner.raw, offset, len, 0);
        }
    }

    pub fn clear_texture(&mut self, texture: &Texture, subresource_range: &ImageSubresourceRange) {
        if self.raw == vk::CommandBuffer::null() {
            return;
        }
        self.keep_alive.push(Box::new(texture.clone()));
        let aspect = aspect_flags(texture.format(), subresource_range.aspect);
        ensure_image_layout(
            &self.device,
            self.raw,
            &texture.inner,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            aspect,
        );
        let is_3d = texture.dimension() == crate::types::TextureDimension::D3;
        let max_layers = if is_3d {
            1
        } else {
            texture
                .depth_or_array_layers()
                .saturating_sub(subresource_range.base_array_layer)
        };
        let range = vk::ImageSubresourceRange {
            aspect_mask: aspect,
            base_mip_level: subresource_range.base_mip_level,
            level_count: subresource_range.mip_level_count.unwrap_or(
                texture
                    .mip_level_count()
                    .saturating_sub(subresource_range.base_mip_level),
            ),
            base_array_layer: if is_3d {
                0
            } else {
                subresource_range.base_array_layer
            },
            layer_count: subresource_range.array_layer_count.unwrap_or(max_layers),
        };
        if texture.format().is_depth_stencil_format() {
            unsafe {
                self.device.raw.cmd_clear_depth_stencil_image(
                    self.raw,
                    texture.inner.raw,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &vk::ClearDepthStencilValue {
                        depth: 0.0,
                        stencil: 0,
                    },
                    &[range],
                );
            }
        } else {
            unsafe {
                self.device.raw.cmd_clear_color_image(
                    self.raw,
                    texture.inner.raw,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &vk::ClearColorValue { float32: [0.0; 4] },
                    &[range],
                );
            }
        }
    }

    pub fn write_timestamp(&mut self, query_set: &QuerySet, query_index: u32) {
        if self.raw == vk::CommandBuffer::null() {
            return;
        }
        self.keep_alive.push(Box::new(query_set.clone()));
        unsafe {
            self.device
                .raw
                .cmd_reset_query_pool(self.raw, query_set.inner.raw, query_index, 1);
            self.device.raw.cmd_write_timestamp(
                self.raw,
                vk::PipelineStageFlags::ALL_COMMANDS,
                query_set.inner.raw,
                query_index,
            );
        }
    }

    pub fn resolve_query_set(
        &mut self,
        query_set: &QuerySet,
        query_range: Range<u32>,
        destination: &Buffer,
        destination_offset: u64,
    ) {
        if self.raw == vk::CommandBuffer::null() || query_range.is_empty() {
            return;
        }
        self.keep_alive.push(Box::new(query_set.clone()));
        self.keep_alive.push(Box::new(destination.clone()));
        let stride = match query_set.inner.ty {
            QueryType::PipelineStatistics(_) => u64::from(query_set.inner.stat_count) * 8,
            _ => 8,
        };
        unsafe {
            self.device.raw.cmd_copy_query_pool_results(
                self.raw,
                query_set.inner.raw,
                query_range.start,
                query_range.len() as u32,
                destination.inner.raw,
                destination_offset,
                stride,
                vk::QueryResultFlags::TYPE_64 | vk::QueryResultFlags::WAIT,
            );
        }
    }

    pub fn build_acceleration_structures<'a>(
        &mut self,
        blas: impl IntoIterator<Item = &'a BlasBuildEntry<'a>>,
        tlas: impl IntoIterator<Item = &'a Tlas>,
    ) {
        let (Some(accel), Some(dev_inner)) = (self.device.accel.as_ref(), Some(&self.device))
        else {
            return;
        };
        if self.raw == vk::CommandBuffer::null() {
            return;
        }
        for entry in blas {
            let crate::types::BlasGeometries::TriangleGeometries(tris) = &entry.geometry;
            let mut geoms = Vec::with_capacity(tris.len());
            let mut ranges = Vec::with_capacity(tris.len());
            for tri in tris {
                self.keep_alive.push(Box::new(tri.vertex_buffer.clone()));
                let vtx_addr = tri.vertex_buffer.inner.device_address
                    + u64::from(tri.first_vertex) * tri.vertex_stride;
                let mut tri_data = vk::AccelerationStructureGeometryTrianglesDataKHR::default()
                    .vertex_format(tri.size.vertex_format.to_vk())
                    .vertex_data(vk::DeviceOrHostAddressConstKHR {
                        device_address: vtx_addr,
                    })
                    .vertex_stride(tri.vertex_stride)
                    .max_vertex(tri.size.vertex_count.saturating_sub(1));
                let prim_count = if let Some(idx_buf) = tri.index_buffer {
                    self.keep_alive.push(Box::new(idx_buf.clone()));
                    let idx_fmt = tri.size.index_format.unwrap_or(IndexFormat::Uint32);
                    let idx_bytes = match idx_fmt {
                        IndexFormat::Uint16 => 2u64,
                        IndexFormat::Uint32 => 4u64,
                    };
                    let idx_addr = idx_buf.inner.device_address
                        + u64::from(tri.first_index.unwrap_or(0)) * idx_bytes;
                    tri_data = tri_data.index_type(idx_fmt.to_vk()).index_data(
                        vk::DeviceOrHostAddressConstKHR {
                            device_address: idx_addr,
                        },
                    );
                    tri.size.index_count.unwrap_or(0) / 3
                } else {
                    tri.size.vertex_count / 3
                };
                let mut geom_flags = vk::GeometryFlagsKHR::empty();
                if tri
                    .size
                    .flags
                    .contains(AccelerationStructureGeometryFlags::OPAQUE)
                {
                    geom_flags |= vk::GeometryFlagsKHR::OPAQUE;
                }
                geoms.push(
                    vk::AccelerationStructureGeometryKHR::default()
                        .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
                        .flags(geom_flags)
                        .geometry(vk::AccelerationStructureGeometryDataKHR {
                            triangles: tri_data,
                        }),
                );
                ranges.push(vk::AccelerationStructureBuildRangeInfoKHR {
                    primitive_count: prim_count,
                    primitive_offset: 0,
                    first_vertex: 0,
                    transform_offset: 0,
                });
            }
            let prim_counts: Vec<u32> = ranges.iter().map(|r| r.primitive_count).collect();
            let mut build_info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
                .ty(vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL)
                .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
                .dst_acceleration_structure(entry.blas.inner.raw)
                .geometries(&geoms);
            let mut size_info = vk::AccelerationStructureBuildSizesInfoKHR::default();
            unsafe {
                accel.get_acceleration_structure_build_sizes(
                    vk::AccelerationStructureBuildTypeKHR::DEVICE,
                    &build_info,
                    &prim_counts,
                    &mut size_info,
                );
            }
            let scratch = dev_inner.create_scratch_buffer(size_info.build_scratch_size.max(256));
            build_info.scratch_data = vk::DeviceOrHostAddressKHR {
                device_address: scratch.inner.device_address,
            };
            self.keep_alive.push(Box::new(entry.blas.clone()));
            self.keep_alive.push(Box::new(scratch));
            let range_ptrs = [ranges.as_slice()];
            unsafe {
                accel.cmd_build_acceleration_structures(self.raw, &[build_info], &range_ptrs)
            };
        }

        let barrier = vk::MemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::ACCELERATION_STRUCTURE_WRITE_KHR)
            .dst_access_mask(vk::AccessFlags::ACCELERATION_STRUCTURE_READ_KHR);
        unsafe {
            dev_inner.raw.cmd_pipeline_barrier(
                self.raw,
                vk::PipelineStageFlags::ACCELERATION_STRUCTURE_BUILD_KHR,
                vk::PipelineStageFlags::ACCELERATION_STRUCTURE_BUILD_KHR,
                vk::DependencyFlags::empty(),
                &[barrier],
                &[],
                &[],
            );
        }

        for tlas_ref in tlas {
            tlas_ref.sync_to_inner();
            let slots = tlas_ref.inner.slots.lock();
            let mut instances: Vec<vk::AccelerationStructureInstanceKHR> = Vec::new();
            for slot in slots.iter().flatten() {
                let mut m = [0.0f32; 12];
                m.copy_from_slice(&slot.transform);
                instances.push(vk::AccelerationStructureInstanceKHR {
                    transform: vk::TransformMatrixKHR { matrix: m },
                    instance_custom_index_and_mask: vk::Packed24_8::new(
                        slot.custom_data,
                        slot.mask,
                    ),
                    instance_shader_binding_table_record_offset_and_flags: vk::Packed24_8::new(
                        0, 0,
                    ),
                    acceleration_structure_reference: vk::AccelerationStructureReferenceKHR {
                        device_handle: slot.blas_device_address,
                    },
                });
            }
            drop(slots);
            let inst_buf = &tlas_ref.inner.instances_buffer;
            if let Some(ptr) = inst_buf.inner.mapped_ptr
                && !instances.is_empty()
            {
                // `AccelerationStructureInstanceKHR` is a repr(C) Vulkan struct that does not
                // implement bytemuck's `NoUninit`, so copy its bytes directly.
                let total = std::mem::size_of_val(instances.as_slice());
                let len = total.min(inst_buf.size() as usize);
                // SAFETY: `instances` is a live slice of plain-data Vulkan structs, and
                // `instances_buffer` is persistently mapped host-visible for `max_instances`.
                unsafe {
                    std::ptr::copy_nonoverlapping(instances.as_ptr().cast::<u8>(), ptr, len);
                }
            }
            let inst_data = vk::AccelerationStructureGeometryInstancesDataKHR::default()
                .array_of_pointers(false)
                .data(vk::DeviceOrHostAddressConstKHR {
                    device_address: inst_buf.inner.device_address,
                });
            let geom = vk::AccelerationStructureGeometryKHR::default()
                .geometry_type(vk::GeometryTypeKHR::INSTANCES)
                .geometry(vk::AccelerationStructureGeometryDataKHR {
                    instances: inst_data,
                });
            let count = instances.len() as u32;
            let geoms = [geom];
            let mut build_info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
                .ty(vk::AccelerationStructureTypeKHR::TOP_LEVEL)
                .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
                .dst_acceleration_structure(tlas_ref.inner.raw)
                .geometries(&geoms);
            let mut size_info = vk::AccelerationStructureBuildSizesInfoKHR::default();
            unsafe {
                accel.get_acceleration_structure_build_sizes(
                    vk::AccelerationStructureBuildTypeKHR::DEVICE,
                    &build_info,
                    &[count],
                    &mut size_info,
                );
            }
            let scratch = dev_inner.create_scratch_buffer(size_info.build_scratch_size.max(256));
            build_info.scratch_data = vk::DeviceOrHostAddressKHR {
                device_address: scratch.inner.device_address,
            };
            self.keep_alive.push(Box::new(tlas_ref.clone()));
            self.keep_alive.push(Box::new(scratch));
            let range = [vk::AccelerationStructureBuildRangeInfoKHR {
                primitive_count: count,
                primitive_offset: 0,
                first_vertex: 0,
                transform_offset: 0,
            }];
            unsafe { accel.cmd_build_acceleration_structures(self.raw, &[build_info], &[&range]) };
        }
    }
}

struct OwnedColorAttachment {
    view: TextureView,
    ops: crate::types::Operations<crate::types::Color>,
}

struct OwnedDepthAttachment {
    view: TextureView,
    depth_ops: Option<crate::types::Operations<f32>>,
}

enum RenderOp {
    SetPipeline(RenderPipeline),
    SetBindGroup {
        index: u32,
        group: Option<BindGroup>,
    },
    SetVertexBuffer {
        slot: u32,
        buffer: Buffer,
        offset: u64,
    },
    SetIndexBuffer {
        buffer: Buffer,
        offset: u64,
        format: IndexFormat,
    },
    SetViewport {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        min_depth: f32,
        max_depth: f32,
    },
    SetScissor {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
    },
    SetBlendConstant([f32; 4]),
    Draw {
        vertices: Range<u32>,
        instances: Range<u32>,
    },
    DrawIndexed {
        indices: Range<u32>,
        base_vertex: i32,
        instances: Range<u32>,
    },
    DrawIndirect {
        buffer: Buffer,
        offset: u64,
    },
    DrawIndexedIndirect {
        buffer: Buffer,
        offset: u64,
    },
    MultiDrawIndexedIndirect {
        buffer: Buffer,
        offset: u64,
        count: u32,
    },
    MultiDrawIndexedIndirectCount {
        buffer: Buffer,
        offset: u64,
        count_buffer: Buffer,
        count_offset: u64,
        max_count: u32,
    },
    BeginStats {
        query_set: QuerySet,
        query_index: u32,
    },
    EndStats(QuerySet, u32),
    WriteTimestamp {
        query_set: QuerySet,
        query_index: u32,
    },
}

pub struct RenderPass<'a> {
    encoder: NonNull<CommandEncoder>,
    _marker: PhantomData<&'a mut CommandEncoder>,
    width: u32,
    height: u32,
    color_attachments: Vec<Option<OwnedColorAttachment>>,
    depth_attachment: Option<OwnedDepthAttachment>,
    timestamp_begin: Option<(QuerySet, u32)>,
    timestamp_end: Option<(QuerySet, u32)>,
    ops: Vec<RenderOp>,
}

// SAFETY: `CommandEncoder` is `Send`, and `RenderPass` holds exclusive logical access to it.
unsafe impl Send for RenderPass<'_> {}

impl RenderPass<'_> {
    pub fn forget_lifetime(self) -> RenderPass<'static> {
        // SAFETY: `RenderPass<'a>` and `RenderPass<'static>` have identical layout; caller ensures
        // `CommandEncoder` outlives and is not concurrently accessed before the pass drops.
        unsafe { std::mem::transmute::<RenderPass<'_>, RenderPass<'static>>(self) }
    }

    pub fn set_pipeline(&mut self, pipeline: &RenderPipeline) {
        self.ops.push(RenderOp::SetPipeline(pipeline.clone()));
    }

    pub fn set_bind_group<'b>(
        &mut self,
        index: u32,
        bind_group: impl Into<Option<&'b BindGroup>>,
        _offsets: &[u32],
    ) {
        let bind_group = bind_group.into();
        self.ops.push(RenderOp::SetBindGroup {
            index,
            group: bind_group.cloned(),
        });
    }

    pub fn set_vertex_buffer(&mut self, slot: u32, slice: BufferSlice<'_>) {
        self.ops.push(RenderOp::SetVertexBuffer {
            slot,
            buffer: slice.buffer.clone(),
            offset: slice.offset,
        });
    }

    pub fn set_index_buffer(&mut self, slice: BufferSlice<'_>, index_format: IndexFormat) {
        self.ops.push(RenderOp::SetIndexBuffer {
            buffer: slice.buffer.clone(),
            offset: slice.offset,
            format: index_format,
        });
    }

    pub fn set_viewport(&mut self, x: f32, y: f32, w: f32, h: f32, min_depth: f32, max_depth: f32) {
        self.ops.push(RenderOp::SetViewport {
            x,
            y,
            w,
            h,
            min_depth,
            max_depth,
        });
    }

    pub fn set_scissor_rect(&mut self, x: u32, y: u32, w: u32, h: u32) {
        self.ops.push(RenderOp::SetScissor { x, y, w, h });
    }

    pub fn set_blend_constant(&mut self, color: crate::types::Color) {
        self.ops.push(RenderOp::SetBlendConstant([
            color.r as f32,
            color.g as f32,
            color.b as f32,
            color.a as f32,
        ]));
    }

    pub fn draw(&mut self, vertices: Range<u32>, instances: Range<u32>) {
        self.ops.push(RenderOp::Draw {
            vertices,
            instances,
        });
    }

    pub fn draw_indexed(&mut self, indices: Range<u32>, base_vertex: i32, instances: Range<u32>) {
        self.ops.push(RenderOp::DrawIndexed {
            indices,
            base_vertex,
            instances,
        });
    }

    pub fn draw_indirect(&mut self, indirect_buffer: &Buffer, indirect_offset: u64) {
        self.ops.push(RenderOp::DrawIndirect {
            buffer: indirect_buffer.clone(),
            offset: indirect_offset,
        });
    }

    pub fn draw_indexed_indirect(&mut self, indirect_buffer: &Buffer, indirect_offset: u64) {
        self.ops.push(RenderOp::DrawIndexedIndirect {
            buffer: indirect_buffer.clone(),
            offset: indirect_offset,
        });
    }

    pub fn multi_draw_indexed_indirect(
        &mut self,
        indirect_buffer: &Buffer,
        indirect_offset: u64,
        count: u32,
    ) {
        self.ops.push(RenderOp::MultiDrawIndexedIndirect {
            buffer: indirect_buffer.clone(),
            offset: indirect_offset,
            count,
        });
    }

    pub fn multi_draw_indexed_indirect_count(
        &mut self,
        indirect_buffer: &Buffer,
        indirect_offset: u64,
        count_buffer: &Buffer,
        count_offset: u64,
        max_count: u32,
    ) {
        self.ops.push(RenderOp::MultiDrawIndexedIndirectCount {
            buffer: indirect_buffer.clone(),
            offset: indirect_offset,
            count_buffer: count_buffer.clone(),
            count_offset,
            max_count,
        });
    }

    pub fn begin_pipeline_statistics_query(&mut self, query_set: &QuerySet, query_index: u32) {
        self.ops.push(RenderOp::BeginStats {
            query_set: query_set.clone(),
            query_index,
        });
    }

    pub fn end_pipeline_statistics_query(&mut self) {
        if let Some((qs, idx)) = self.ops.iter().rev().find_map(|op| match op {
            RenderOp::BeginStats {
                query_set,
                query_index,
            } => Some((query_set.clone(), *query_index)),
            _ => None,
        }) {
            self.ops.push(RenderOp::EndStats(qs, idx));
        }
    }

    pub fn write_timestamp(&mut self, query_set: &QuerySet, query_index: u32) {
        self.ops.push(RenderOp::WriteTimestamp {
            query_set: query_set.clone(),
            query_index,
        });
    }
}

impl Drop for RenderPass<'_> {
    fn drop(&mut self) {
        // SAFETY: `CommandEncoder` outlives `RenderPass` and is not aliased during pass replay.
        let encoder = unsafe { self.encoder.as_mut() };
        let cmd = encoder.raw;
        if cmd == vk::CommandBuffer::null() {
            return;
        }
        let dev = &encoder.device;

        // 1. Emit resource image layout barriers BEFORE starting the Vulkan render pass.
        for op in &self.ops {
            if let RenderOp::SetBindGroup {
                group: Some(bg), ..
            } = op
            {
                for view in &bg.inner.sampled_views {
                    ensure_image_layout(
                        dev,
                        cmd,
                        &view.inner.texture.inner,
                        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                        view.inner.aspect,
                    );
                }
                for view in &bg.inner.storage_views {
                    ensure_image_layout(
                        dev,
                        cmd,
                        &view.inner.texture.inner,
                        vk::ImageLayout::GENERAL,
                        view.inner.aspect,
                    );
                }
            } else if let RenderOp::BeginStats {
                query_set,
                query_index,
            }
            | RenderOp::WriteTimestamp {
                query_set,
                query_index,
            } = op
            {
                unsafe {
                    dev.raw
                        .cmd_reset_query_pool(cmd, query_set.inner.raw, *query_index, 1);
                }
                encoder.keep_alive.push(Box::new(query_set.clone()));
            }
        }

        // 2. Build render pass + framebuffer matching attachment layouts and clear ops.
        let mut color_formats = Vec::with_capacity(self.color_attachments.len());
        let mut color_ops = Vec::with_capacity(self.color_attachments.len());
        let mut color_initial = Vec::with_capacity(self.color_attachments.len());
        let mut fb_views = Vec::with_capacity(self.color_attachments.len() + 1);
        let mut clear_values = Vec::with_capacity(self.color_attachments.len() + 1);

        for maybe in &self.color_attachments {
            if let Some(att) = maybe {
                let fmt = att.view.inner.format;
                let tex = &att.view.inner.texture.inner;
                color_formats.push(Some(fmt));
                let load_clear = matches!(att.ops.load, LoadOp::Clear(_));
                let init = if load_clear {
                    vk::ImageLayout::UNDEFINED
                } else {
                    let cur = *tex.layout.lock();
                    if cur == vk::ImageLayout::UNDEFINED {
                        ensure_image_layout(
                            dev,
                            cmd,
                            tex,
                            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                            vk::ImageAspectFlags::COLOR,
                        );
                        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
                    } else {
                        cur
                    }
                };
                color_initial.push(init);
                color_ops.push((load_clear, att.ops.store == StoreOp::Store));
                fb_views.push(att.view.inner.raw);
                let c = match att.ops.load {
                    LoadOp::Clear(c) => [c.r as f32, c.g as f32, c.b as f32, c.a as f32],
                    LoadOp::Load => [0.0; 4],
                };
                clear_values.push(vk::ClearValue {
                    color: vk::ClearColorValue { float32: c },
                });
                encoder.keep_alive.push(Box::new(att.view.clone()));
            } else {
                color_formats.push(None);
                color_initial.push(vk::ImageLayout::UNDEFINED);
                color_ops.push((false, false));
            }
        }

        let mut depth_spec = None;
        if let Some(ds) = &self.depth_attachment {
            let fmt = ds.view.inner.format;
            let tex = &ds.view.inner.texture.inner;
            let load_clear = ds
                .depth_ops
                .is_some_and(|o| matches!(o.load, LoadOp::Clear(_)));
            let store = ds.depth_ops.is_some_and(|o| o.store == StoreOp::Store);
            let init = if load_clear {
                vk::ImageLayout::UNDEFINED
            } else {
                let cur = *tex.layout.lock();
                if cur == vk::ImageLayout::UNDEFINED {
                    ensure_image_layout(
                        dev,
                        cmd,
                        tex,
                        vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                        ds.view.inner.aspect,
                    );
                    vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL
                } else {
                    cur
                }
            };
            depth_spec = Some((fmt, init, load_clear, store));
            fb_views.push(ds.view.inner.raw);
            let d = ds
                .depth_ops
                .and_then(|o| match o.load {
                    LoadOp::Clear(v) => Some(v),
                    LoadOp::Load => None,
                })
                .unwrap_or(0.0);
            clear_values.push(vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: d,
                    stencil: 0,
                },
            });
            encoder.keep_alive.push(Box::new(ds.view.clone()));
        }

        let rp = match dev.get_render_pass(&color_formats, &color_initial, &color_ops, depth_spec) {
            Ok(rp) => rp,
            Err(e) => {
                log::warn!("horizon-vk render pass error: {e}");
                return;
            }
        };
        let fb = match dev.get_or_create_framebuffer(rp, &fb_views, self.width, self.height) {
            Ok(fb) => fb,
            Err(e) => {
                log::warn!("horizon-vk framebuffer error: {e}");
                return;
            }
        };

        if let Some((qs, idx)) = &self.timestamp_begin {
            unsafe {
                dev.raw.cmd_reset_query_pool(cmd, qs.inner.raw, *idx, 1);
                dev.raw.cmd_write_timestamp(
                    cmd,
                    vk::PipelineStageFlags::TOP_OF_PIPE,
                    qs.inner.raw,
                    *idx,
                );
            }
            encoder.keep_alive.push(Box::new(qs.clone()));
        }
        if let Some((qs, idx)) = &self.timestamp_end {
            unsafe {
                dev.raw.cmd_reset_query_pool(cmd, qs.inner.raw, *idx, 1);
            }
            encoder.keep_alive.push(Box::new(qs.clone()));
        }

        let rp_begin = vk::RenderPassBeginInfo::default()
            .render_pass(rp)
            .framebuffer(fb)
            .render_area(vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: vk::Extent2D {
                    width: self.width,
                    height: self.height,
                },
            })
            .clear_values(&clear_values);

        unsafe {
            dev.raw
                .cmd_begin_render_pass(cmd, &rp_begin, vk::SubpassContents::INLINE);
            dev.raw.cmd_set_viewport(
                cmd,
                0,
                &[vk::Viewport {
                    x: 0.0,
                    y: self.height as f32,
                    width: self.width as f32,
                    height: -(self.height as f32),
                    min_depth: 0.0,
                    max_depth: 1.0,
                }],
            );
            dev.raw.cmd_set_scissor(
                cmd,
                0,
                &[vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent: vk::Extent2D {
                        width: self.width,
                        height: self.height,
                    },
                }],
            );
            dev.raw.cmd_set_blend_constants(cmd, &[0.0; 4]);
        }

        let mut current_layout = vk::PipelineLayout::null();
        let mut current_remap: Vec<Option<u32>> = Vec::new();
        let mut bound_groups: [Option<BindGroup>; 8] = std::array::from_fn(|_| None);
        for op in self.ops.drain(..) {
            match op {
                RenderOp::SetPipeline(p) => {
                    if p.inner.raw != vk::Pipeline::null() {
                        current_layout = p.inner.layout_raw;
                        current_remap = p.inner.set_remap.clone();
                        unsafe {
                            dev.raw.cmd_bind_pipeline(
                                cmd,
                                vk::PipelineBindPoint::GRAPHICS,
                                p.inner.raw,
                            );
                        }
                        encoder.keep_alive.push(Box::new(p));
                        for (idx, maybe_bg) in bound_groups.iter().enumerate() {
                            if let Some(bg) = maybe_bg
                                && bg.inner.raw != vk::DescriptorSet::null()
                                && let Some(mapped) =
                                    current_remap.get(idx).copied().unwrap_or(Some(idx as u32))
                            {
                                unsafe {
                                    dev.raw.cmd_bind_descriptor_sets(
                                        cmd,
                                        vk::PipelineBindPoint::GRAPHICS,
                                        current_layout,
                                        mapped,
                                        &[bg.inner.raw],
                                        &[],
                                    );
                                }
                            }
                        }
                    }
                }
                RenderOp::SetBindGroup { index, group } => {
                    if let Some(slot) = bound_groups.get_mut(index as usize) {
                        *slot = group.clone();
                    }
                    if let Some(bg) = group
                        && bg.inner.raw != vk::DescriptorSet::null()
                    {
                        encoder.keep_alive.push(Box::new(bg.clone()));
                        if current_layout != vk::PipelineLayout::null()
                            && let Some(mapped) = current_remap
                                .get(index as usize)
                                .copied()
                                .unwrap_or(Some(index))
                        {
                            unsafe {
                                dev.raw.cmd_bind_descriptor_sets(
                                    cmd,
                                    vk::PipelineBindPoint::GRAPHICS,
                                    current_layout,
                                    mapped,
                                    &[bg.inner.raw],
                                    &[],
                                );
                            }
                        }
                    }
                }
                RenderOp::SetVertexBuffer {
                    slot,
                    buffer,
                    offset,
                } => {
                    unsafe {
                        dev.raw
                            .cmd_bind_vertex_buffers(cmd, slot, &[buffer.inner.raw], &[offset]);
                    }
                    encoder.keep_alive.push(Box::new(buffer));
                }
                RenderOp::SetIndexBuffer {
                    buffer,
                    offset,
                    format,
                } => {
                    unsafe {
                        dev.raw.cmd_bind_index_buffer(
                            cmd,
                            buffer.inner.raw,
                            offset,
                            format.to_vk(),
                        );
                    }
                    encoder.keep_alive.push(Box::new(buffer));
                }
                RenderOp::SetViewport {
                    x,
                    y,
                    w,
                    h,
                    min_depth,
                    max_depth,
                } => unsafe {
                    dev.raw.cmd_set_viewport(
                        cmd,
                        0,
                        &[vk::Viewport {
                            x,
                            y: y + h,
                            width: w,
                            height: -h,
                            min_depth,
                            max_depth,
                        }],
                    );
                },
                RenderOp::SetScissor { x, y, w, h } => unsafe {
                    dev.raw.cmd_set_scissor(
                        cmd,
                        0,
                        &[vk::Rect2D {
                            offset: vk::Offset2D {
                                x: x as i32,
                                y: y as i32,
                            },
                            extent: vk::Extent2D {
                                width: w,
                                height: h,
                            },
                        }],
                    );
                },
                RenderOp::SetBlendConstant(c) => {
                    unsafe { dev.raw.cmd_set_blend_constants(cmd, &c) };
                }
                RenderOp::Draw {
                    vertices,
                    instances,
                } => unsafe {
                    dev.raw.cmd_draw(
                        cmd,
                        vertices.len() as u32,
                        instances.len() as u32,
                        vertices.start,
                        instances.start,
                    );
                },
                RenderOp::DrawIndexed {
                    indices,
                    base_vertex,
                    instances,
                } => unsafe {
                    dev.raw.cmd_draw_indexed(
                        cmd,
                        indices.len() as u32,
                        instances.len() as u32,
                        indices.start,
                        base_vertex,
                        instances.start,
                    );
                },
                RenderOp::DrawIndirect { buffer, offset } => {
                    unsafe {
                        dev.raw
                            .cmd_draw_indirect(cmd, buffer.inner.raw, offset, 1, 16);
                    }
                    encoder.keep_alive.push(Box::new(buffer));
                }
                RenderOp::DrawIndexedIndirect { buffer, offset } => {
                    unsafe {
                        dev.raw
                            .cmd_draw_indexed_indirect(cmd, buffer.inner.raw, offset, 1, 20);
                    }
                    encoder.keep_alive.push(Box::new(buffer));
                }
                RenderOp::MultiDrawIndexedIndirect {
                    buffer,
                    offset,
                    count,
                } => {
                    if count > 0 {
                        unsafe {
                            dev.raw.cmd_draw_indexed_indirect(
                                cmd,
                                buffer.inner.raw,
                                offset,
                                count,
                                20,
                            );
                        }
                        encoder.keep_alive.push(Box::new(buffer));
                    }
                }
                RenderOp::MultiDrawIndexedIndirectCount {
                    buffer,
                    offset,
                    count_buffer,
                    count_offset,
                    max_count,
                } => {
                    if let Some(ext) = dev.draw_indirect_count.as_ref() {
                        unsafe {
                            ext.cmd_draw_indexed_indirect_count(
                                cmd,
                                buffer.inner.raw,
                                offset,
                                count_buffer.inner.raw,
                                count_offset,
                                max_count,
                                20,
                            );
                        }
                    }
                    encoder.keep_alive.push(Box::new(buffer));
                    encoder.keep_alive.push(Box::new(count_buffer));
                }
                RenderOp::BeginStats {
                    query_set,
                    query_index,
                } => unsafe {
                    dev.raw.cmd_begin_query(
                        cmd,
                        query_set.inner.raw,
                        query_index,
                        vk::QueryControlFlags::empty(),
                    );
                },
                RenderOp::EndStats(qs, idx) => {
                    unsafe { dev.raw.cmd_end_query(cmd, qs.inner.raw, idx) };
                }
                RenderOp::WriteTimestamp {
                    query_set,
                    query_index,
                } => unsafe {
                    dev.raw.cmd_write_timestamp(
                        cmd,
                        vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                        query_set.inner.raw,
                        query_index,
                    );
                },
            }
        }

        unsafe { dev.raw.cmd_end_render_pass(cmd) };

        for att in self.color_attachments.iter().flatten() {
            *att.view.inner.texture.inner.layout.lock() = vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL;
        }
        if let Some(ds) = &self.depth_attachment {
            *ds.view.inner.texture.inner.layout.lock() =
                vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL;
        }
        if let Some((qs, idx)) = &self.timestamp_end {
            unsafe {
                dev.raw.cmd_write_timestamp(
                    cmd,
                    vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                    qs.inner.raw,
                    *idx,
                );
            }
        }
    }
}

pub struct ComputePass<'a> {
    encoder: &'a mut CommandEncoder,
    current_layout: vk::PipelineLayout,
    current_remap: Vec<Option<u32>>,
    bound_groups: [Option<BindGroup>; 8],
    timestamp_end: Option<(QuerySet, u32)>,
}

impl ComputePass<'_> {
    pub fn set_pipeline(&mut self, pipeline: &ComputePipeline) {
        if self.encoder.raw == vk::CommandBuffer::null()
            || pipeline.inner.raw == vk::Pipeline::null()
        {
            return;
        }
        self.current_layout = pipeline.inner.layout_raw;
        self.current_remap = pipeline.inner.set_remap.clone();
        unsafe {
            self.encoder.device.raw.cmd_bind_pipeline(
                self.encoder.raw,
                vk::PipelineBindPoint::COMPUTE,
                pipeline.inner.raw,
            );
        }
        self.encoder.keep_alive.push(Box::new(pipeline.clone()));
        for (idx, maybe_bg) in self.bound_groups.iter().enumerate() {
            if let Some(bg) = maybe_bg
                && bg.inner.raw != vk::DescriptorSet::null()
                && let Some(mapped) = self
                    .current_remap
                    .get(idx)
                    .copied()
                    .unwrap_or(Some(idx as u32))
            {
                unsafe {
                    self.encoder.device.raw.cmd_bind_descriptor_sets(
                        self.encoder.raw,
                        vk::PipelineBindPoint::COMPUTE,
                        self.current_layout,
                        mapped,
                        &[bg.inner.raw],
                        &[],
                    );
                }
            }
        }
    }

    pub fn set_bind_group<'b>(
        &mut self,
        index: u32,
        bind_group: impl Into<Option<&'b BindGroup>>,
        _offsets: &[u32],
    ) {
        let bind_group = bind_group.into();
        if let Some(slot) = self.bound_groups.get_mut(index as usize) {
            *slot = bind_group.cloned();
        }
        if self.encoder.raw == vk::CommandBuffer::null() {
            return;
        }
        if let Some(bg) = bind_group
            && bg.inner.raw != vk::DescriptorSet::null()
        {
            for view in &bg.inner.sampled_views {
                ensure_image_layout(
                    &self.encoder.device,
                    self.encoder.raw,
                    &view.inner.texture.inner,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                    view.inner.aspect,
                );
            }
            for view in &bg.inner.storage_views {
                ensure_image_layout(
                    &self.encoder.device,
                    self.encoder.raw,
                    &view.inner.texture.inner,
                    vk::ImageLayout::GENERAL,
                    view.inner.aspect,
                );
            }
            self.encoder.keep_alive.push(Box::new(bg.clone()));
            if self.current_layout != vk::PipelineLayout::null()
                && let Some(mapped) = self
                    .current_remap
                    .get(index as usize)
                    .copied()
                    .unwrap_or(Some(index))
            {
                unsafe {
                    self.encoder.device.raw.cmd_bind_descriptor_sets(
                        self.encoder.raw,
                        vk::PipelineBindPoint::COMPUTE,
                        self.current_layout,
                        mapped,
                        &[bg.inner.raw],
                        &[],
                    );
                }
            }
        }
    }

    pub fn write_timestamp(&mut self, query_set: &QuerySet, query_index: u32) {
        self.encoder.write_timestamp(query_set, query_index);
    }

    pub fn dispatch_workgroups(&mut self, x: u32, y: u32, z: u32) {
        if self.encoder.raw == vk::CommandBuffer::null() || x == 0 || y == 0 || z == 0 {
            return;
        }
        unsafe {
            self.encoder
                .device
                .raw
                .cmd_dispatch(self.encoder.raw, x, y, z);
            // Synchronize shader image/buffer writes before subsequent compute or graphics reads.
            let barrier = vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::SHADER_WRITE)
                .dst_access_mask(vk::AccessFlags::SHADER_READ | vk::AccessFlags::SHADER_WRITE);
            self.encoder.device.raw.cmd_pipeline_barrier(
                self.encoder.raw,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::PipelineStageFlags::COMPUTE_SHADER
                    | vk::PipelineStageFlags::VERTEX_SHADER
                    | vk::PipelineStageFlags::FRAGMENT_SHADER,
                vk::DependencyFlags::empty(),
                &[barrier],
                &[],
                &[],
            );
        }
    }
}

impl Drop for ComputePass<'_> {
    fn drop(&mut self) {
        if self.encoder.raw == vk::CommandBuffer::null() {
            return;
        }
        if let Some((qs, idx)) = &self.timestamp_end {
            unsafe {
                self.encoder.device.raw.cmd_reset_query_pool(
                    self.encoder.raw,
                    qs.inner.raw,
                    *idx,
                    1,
                );
                self.encoder.device.raw.cmd_write_timestamp(
                    self.encoder.raw,
                    vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                    qs.inner.raw,
                    *idx,
                );
            }
            self.encoder.keep_alive.push(Box::new(qs.clone()));
        }
        // Compute dispatches may write storage buffers or storage images read by later passes.
        let barrier = vk::MemoryBarrier::default()
            .src_access_mask(vk::AccessFlags::SHADER_WRITE)
            .dst_access_mask(
                vk::AccessFlags::SHADER_READ
                    | vk::AccessFlags::SHADER_WRITE
                    | vk::AccessFlags::INDIRECT_COMMAND_READ
                    | vk::AccessFlags::VERTEX_ATTRIBUTE_READ
                    | vk::AccessFlags::TRANSFER_READ,
            );
        unsafe {
            self.encoder.device.raw.cmd_pipeline_barrier(
                self.encoder.raw,
                vk::PipelineStageFlags::COMPUTE_SHADER,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::DependencyFlags::empty(),
                &[barrier],
                &[],
                &[],
            );
        }
    }
}
