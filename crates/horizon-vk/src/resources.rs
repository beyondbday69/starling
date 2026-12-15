//! GPU resource types wrapping raw Vulkan objects and `gpu-allocator` memory blocks.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::num::NonZeroU64;
use std::ops::{Bound, Deref, DerefMut, Index, IndexMut, RangeBounds};
use std::sync::Arc;

use ash::vk;
use gpu_allocator::vulkan::Allocation;
use parking_lot::Mutex;

use crate::backend::DeviceInner;
use crate::types::{
    BindGroupLayoutEntry, BindingResource, BufferBinding, BufferUsages, Extent3d, MapMode,
    Origin3d, PipelineLayoutDescriptor, QueryType, TexelCopyTextureInfo, TextureAspect,
    TextureDimension, TextureFormat, TextureUsages, TextureViewDimension, TlasInstance,
};

/// Error returned when mapping a buffer fails or the buffer is not host-visible.
#[derive(Clone, Debug)]
pub struct BufferAsyncError(pub String);

impl fmt::Display for BufferAsyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BufferAsyncError {}

pub(crate) struct BufferInner {
    pub device: Arc<DeviceInner>,
    pub raw: vk::Buffer,
    pub allocation: Mutex<Option<Allocation>>,
    pub size: u64,
    pub usage: BufferUsages,
    pub host_visible: bool,
    pub mapped_ptr: Option<*mut u8>,
    pub device_address: u64,
    pub label: Option<String>,
}

// SAFETY: Vulkan buffers and host-coherent pointers are synchronized via Vulkan fences and mutexes.
unsafe impl Send for BufferInner {}
unsafe impl Sync for BufferInner {}

impl Drop for BufferInner {
    fn drop(&mut self) {
        if let Some(alloc) = self.allocation.lock().take() {
            self.device.free_allocation(alloc);
        }
        if self.raw != vk::Buffer::null() {
            unsafe { self.device.raw.destroy_buffer(self.raw, None) };
        }
    }
}

#[derive(Clone)]
pub struct Buffer {
    pub(crate) inner: Arc<BufferInner>,
}

impl PartialEq for Buffer {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for Buffer {}

impl Hash for Buffer {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (Arc::as_ptr(&self.inner) as usize).hash(state);
    }
}

impl fmt::Debug for Buffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Buffer")
            .field("label", &self.inner.label)
            .field("size", &self.inner.size)
            .finish()
    }
}

impl Buffer {
    pub fn size(&self) -> u64 {
        self.inner.size
    }

    pub fn usage(&self) -> BufferUsages {
        self.inner.usage
    }

    pub fn slice(&self, bounds: impl RangeBounds<u64>) -> BufferSlice<'_> {
        let (offset, size) = resolve_range(bounds, self.inner.size);
        BufferSlice {
            buffer: self,
            offset,
            size,
        }
    }

    pub fn as_entire_binding(&self) -> BindingResource<'_> {
        BindingResource::Buffer(self.as_entire_buffer_binding())
    }

    pub fn as_entire_buffer_binding(&self) -> BufferBinding<'_> {
        BufferBinding {
            buffer: self,
            offset: 0,
            size: NonZeroU64::new(self.inner.size),
        }
    }

    pub fn map_async(
        &self,
        mode: MapMode,
        bounds: impl RangeBounds<u64>,
        callback: impl FnOnce(Result<(), BufferAsyncError>) + Send + 'static,
    ) {
        self.slice(bounds).map_async(mode, callback);
    }

    pub fn get_mapped_range(
        &self,
        bounds: impl RangeBounds<u64>,
    ) -> Result<BufferView<'_>, BufferAsyncError> {
        self.slice(bounds).get_mapped_range()
    }

    pub fn get_mapped_range_mut(
        &self,
        bounds: impl RangeBounds<u64>,
    ) -> Result<BufferViewMut<'_>, BufferAsyncError> {
        self.slice(bounds).get_mapped_range_mut()
    }

    pub fn unmap(&self) {
        if self.inner.host_visible
            && let Some(alloc) = self.inner.allocation.lock().as_ref()
            && self.inner.size > 0
        {
            let _ = unsafe {
                self.inner
                    .device
                    .raw
                    .flush_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                        .memory(alloc.memory())
                        .offset(alloc.offset())
                        .size(vk::WHOLE_SIZE)])
            };
        }
    }

    pub fn destroy(&self) {}
}

fn resolve_range(bounds: impl RangeBounds<u64>, total: u64) -> (u64, u64) {
    let start = match bounds.start_bound() {
        Bound::Included(&s) => s,
        Bound::Excluded(&s) => s.saturating_add(1),
        Bound::Unbounded => 0,
    };
    let end = match bounds.end_bound() {
        Bound::Included(&e) => e.saturating_add(1),
        Bound::Excluded(&e) => e,
        Bound::Unbounded => total,
    };
    let start = start.min(total);
    let size = end.saturating_sub(start).min(total - start);
    (start, size)
}

#[derive(Clone, Copy)]
pub struct BufferSlice<'a> {
    pub(crate) buffer: &'a Buffer,
    pub(crate) offset: u64,
    pub(crate) size: u64,
}

impl<'a> BufferSlice<'a> {
    pub fn slice(&self, bounds: impl RangeBounds<u64>) -> BufferSlice<'a> {
        let (rel_off, rel_size) = resolve_range(bounds, self.size);
        BufferSlice {
            buffer: self.buffer,
            offset: self.offset + rel_off,
            size: rel_size,
        }
    }

    pub fn buffer(&self) -> &'a Buffer {
        self.buffer
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    pub fn size(&self) -> Option<NonZeroU64> {
        NonZeroU64::new(self.size)
    }

    pub fn map_async(
        &self,
        _mode: MapMode,
        callback: impl FnOnce(Result<(), BufferAsyncError>) + Send + 'static,
    ) {
        if !self.buffer.inner.host_visible || self.buffer.inner.mapped_ptr.is_none() {
            callback(Err(BufferAsyncError(
                "Buffer was not created with MAP_READ or MAP_WRITE".into(),
            )));
            return;
        }
        self.buffer
            .inner
            .device
            .enqueue_map_callback(Box::new(move || callback(Ok(()))));
    }

    pub fn get_mapped_range(&self) -> Result<BufferView<'a>, BufferAsyncError> {
        let Some(ptr) = self.buffer.inner.mapped_ptr else {
            return Err(BufferAsyncError("Buffer is not host-visible".into()));
        };
        if let Some(alloc) = self.buffer.inner.allocation.lock().as_ref() {
            let _ = unsafe {
                self.buffer
                    .inner
                    .device
                    .raw
                    .invalidate_mapped_memory_ranges(&[vk::MappedMemoryRange::default()
                        .memory(alloc.memory())
                        .offset(alloc.offset())
                        .size(vk::WHOLE_SIZE)])
            };
        }
        let slice = if self.size == 0 {
            &[]
        } else {
            // SAFETY: Allocation remains valid for the lifetime of `self.buffer`, bounded within buffer size.
            unsafe { std::slice::from_raw_parts(ptr.add(self.offset as usize), self.size as usize) }
        };
        Ok(BufferView { slice })
    }

    pub fn get_mapped_range_mut(&self) -> Result<BufferViewMut<'a>, BufferAsyncError> {
        let Some(ptr) = self.buffer.inner.mapped_ptr else {
            return Err(BufferAsyncError("Buffer is not host-visible".into()));
        };
        let slice = if self.size == 0 {
            &mut []
        } else {
            // SAFETY: Caller has exclusive GPU/CPU access for this host-visible mapped range.
            unsafe {
                std::slice::from_raw_parts_mut(ptr.add(self.offset as usize), self.size as usize)
            }
        };
        Ok(BufferViewMut {
            buffer: self.buffer,
            slice,
        })
    }
}

pub struct BufferView<'a> {
    slice: &'a [u8],
}

impl Deref for BufferView<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.slice
    }
}

pub struct BufferViewMut<'a> {
    buffer: &'a Buffer,
    slice: &'a mut [u8],
}

impl BufferViewMut<'_> {
    pub fn slice(&mut self, bounds: impl RangeBounds<usize>) -> &mut [u8] {
        let len = self.slice.len();
        let start = match bounds.start_bound() {
            Bound::Included(&s) => s,
            Bound::Excluded(&s) => s + 1,
            Bound::Unbounded => 0,
        };
        let end = match bounds.end_bound() {
            Bound::Included(&e) => e + 1,
            Bound::Excluded(&e) => e,
            Bound::Unbounded => len,
        };
        &mut self.slice[start..end]
    }
}

impl Deref for BufferViewMut<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        self.slice
    }
}

impl DerefMut for BufferViewMut<'_> {
    fn deref_mut(&mut self) -> &mut [u8] {
        self.slice
    }
}

impl Drop for BufferViewMut<'_> {
    fn drop(&mut self) {
        self.buffer.unmap();
    }
}

pub(crate) struct TextureInner {
    pub device: Arc<DeviceInner>,
    pub raw: vk::Image,
    pub allocation: Mutex<Option<Allocation>>,
    pub size: Extent3d,
    pub mip_level_count: u32,
    pub sample_count: u32,
    pub dimension: TextureDimension,
    pub format: TextureFormat,
    pub usage: TextureUsages,
    pub layout: Mutex<vk::ImageLayout>,
    pub owns_image: bool,
    pub label: Option<String>,
}

// SAFETY: Vulkan images are reference-counted and layout transitions are synchronized cleanly.
unsafe impl Send for TextureInner {}
unsafe impl Sync for TextureInner {}

impl Drop for TextureInner {
    fn drop(&mut self) {
        if let Some(alloc) = self.allocation.lock().take() {
            self.device.free_allocation(alloc);
        }
        if self.owns_image && self.raw != vk::Image::null() {
            unsafe { self.device.raw.destroy_image(self.raw, None) };
        }
    }
}

#[derive(Clone)]
pub struct Texture {
    pub(crate) inner: Arc<TextureInner>,
}

impl PartialEq for Texture {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for Texture {}

impl Hash for Texture {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (Arc::as_ptr(&self.inner) as usize).hash(state);
    }
}

impl fmt::Debug for Texture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Texture")
            .field("label", &self.inner.label)
            .field("size", &self.inner.size)
            .field("format", &self.inner.format)
            .finish()
    }
}

impl Texture {
    pub fn size(&self) -> Extent3d {
        self.inner.size
    }

    pub fn width(&self) -> u32 {
        self.inner.size.width
    }

    pub fn height(&self) -> u32 {
        self.inner.size.height
    }

    pub fn depth_or_array_layers(&self) -> u32 {
        self.inner.size.depth_or_array_layers
    }

    pub fn mip_level_count(&self) -> u32 {
        self.inner.mip_level_count
    }

    pub fn sample_count(&self) -> u32 {
        self.inner.sample_count
    }

    pub fn dimension(&self) -> TextureDimension {
        self.inner.dimension
    }

    pub fn format(&self) -> TextureFormat {
        self.inner.format
    }

    pub fn usage(&self) -> TextureUsages {
        self.inner.usage
    }

    pub fn as_image_copy(&self) -> TexelCopyTextureInfo<'_> {
        TexelCopyTextureInfo {
            texture: self,
            mip_level: 0,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        }
    }

    pub fn create_view(&self, desc: &crate::types::TextureViewDescriptor<'_>) -> TextureView {
        let view_format = desc.format.unwrap_or(self.inner.format);
        let default_dim = match self.inner.dimension {
            TextureDimension::D1 => TextureViewDimension::D1,
            TextureDimension::D2 => {
                if self.inner.size.depth_or_array_layers > 1 {
                    TextureViewDimension::D2Array
                } else {
                    TextureViewDimension::D2
                }
            }
            TextureDimension::D3 => TextureViewDimension::D3,
        };
        let dim = desc.dimension.unwrap_or(default_dim);
        let view_type = match dim {
            TextureViewDimension::D1 => vk::ImageViewType::TYPE_1D,
            TextureViewDimension::D2 => vk::ImageViewType::TYPE_2D,
            TextureViewDimension::D2Array => vk::ImageViewType::TYPE_2D_ARRAY,
            TextureViewDimension::Cube => vk::ImageViewType::CUBE,
            TextureViewDimension::CubeArray => vk::ImageViewType::CUBE_ARRAY,
            TextureViewDimension::D3 => vk::ImageViewType::TYPE_3D,
        };
        let aspect_mask = aspect_flags(self.inner.format, desc.aspect);
        let mip_count = desc
            .mip_level_count
            .unwrap_or_else(|| {
                self.inner
                    .mip_level_count
                    .saturating_sub(desc.base_mip_level)
            })
            .max(1);
        let layer_count = desc
            .array_layer_count
            .unwrap_or_else(|| {
                if self.inner.dimension == TextureDimension::D2 {
                    self.inner
                        .size
                        .depth_or_array_layers
                        .saturating_sub(desc.base_array_layer)
                } else {
                    1
                }
            })
            .max(1);
        let info = vk::ImageViewCreateInfo::default()
            .image(self.inner.raw)
            .view_type(view_type)
            .format(view_format.to_vk())
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask,
                base_mip_level: desc.base_mip_level,
                level_count: mip_count,
                base_array_layer: desc.base_array_layer,
                layer_count,
            });
        let raw =
            unsafe { self.inner.device.raw.create_image_view(&info, None) }.unwrap_or_else(|e| {
                crate::error::ErrorState::record(
                    &self.inner.device.errors,
                    crate::error::Error::Internal {
                        source: "vkCreateImageView".into(),
                        description: format!("{e:?}"),
                    },
                );
                vk::ImageView::null()
            });
        TextureView {
            inner: Arc::new(TextureViewInner {
                texture: self.clone(),
                raw,
                format: view_format,
                aspect: aspect_mask,
            }),
        }
    }

    pub fn destroy(&self) {}
}

pub(crate) fn aspect_flags(format: TextureFormat, aspect: TextureAspect) -> vk::ImageAspectFlags {
    match aspect {
        TextureAspect::DepthOnly => vk::ImageAspectFlags::DEPTH,
        TextureAspect::StencilOnly => vk::ImageAspectFlags::STENCIL,
        TextureAspect::All => {
            if format.is_depth_stencil_format() {
                if format == TextureFormat::Depth24PlusStencil8 {
                    vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
                } else {
                    vk::ImageAspectFlags::DEPTH
                }
            } else {
                vk::ImageAspectFlags::COLOR
            }
        }
    }
}

pub(crate) struct TextureViewInner {
    pub texture: Texture,
    pub raw: vk::ImageView,
    pub format: TextureFormat,
    pub aspect: vk::ImageAspectFlags,
}

impl Drop for TextureViewInner {
    fn drop(&mut self) {
        if self.raw != vk::ImageView::null() {
            unsafe {
                self.texture
                    .inner
                    .device
                    .raw
                    .destroy_image_view(self.raw, None)
            };
        }
    }
}

#[derive(Clone)]
pub struct TextureView {
    pub(crate) inner: Arc<TextureViewInner>,
}

impl PartialEq for TextureView {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for TextureView {}

impl Hash for TextureView {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (Arc::as_ptr(&self.inner) as usize).hash(state);
    }
}

impl fmt::Debug for TextureView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextureView")
            .field("format", &self.inner.format)
            .finish()
    }
}

impl TextureView {
    pub fn texture(&self) -> &Texture {
        &self.inner.texture
    }
}

pub(crate) struct SamplerInner {
    pub device: Arc<DeviceInner>,
    pub raw: vk::Sampler,
}

impl Drop for SamplerInner {
    fn drop(&mut self) {
        if self.raw != vk::Sampler::null() {
            unsafe { self.device.raw.destroy_sampler(self.raw, None) };
        }
    }
}

#[derive(Clone)]
pub struct Sampler {
    pub(crate) inner: Arc<SamplerInner>,
}

pub(crate) struct BindGroupLayoutInner {
    pub device: Arc<DeviceInner>,
    pub raw: vk::DescriptorSetLayout,
    pub entries: Vec<BindGroupLayoutEntry>,
}

impl Drop for BindGroupLayoutInner {
    fn drop(&mut self) {
        if self.raw != vk::DescriptorSetLayout::null() {
            unsafe {
                self.device
                    .raw
                    .destroy_descriptor_set_layout(self.raw, None);
            }
        }
    }
}

#[derive(Clone)]
pub struct BindGroupLayout {
    pub(crate) inner: Arc<BindGroupLayoutInner>,
}

impl fmt::Debug for BindGroupLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BindGroupLayout")
            .field("entries", &self.inner.entries)
            .finish()
    }
}

pub(crate) struct BindGroupInner {
    pub device: Arc<DeviceInner>,
    pub raw: vk::DescriptorSet,
    pub pool: vk::DescriptorPool,
    pub _keep_buffers: Vec<Buffer>,
    pub sampled_views: Vec<TextureView>,
    pub storage_views: Vec<TextureView>,
    pub _keep_samplers: Vec<Sampler>,
    pub _keep_tlas: Vec<Tlas>,
}

impl Drop for BindGroupInner {
    fn drop(&mut self) {
        if self.raw != vk::DescriptorSet::null() && self.pool != vk::DescriptorPool::null() {
            self.device.free_descriptor_set(self.pool, self.raw);
        }
    }
}

#[derive(Clone)]
pub struct BindGroup {
    pub(crate) inner: Arc<BindGroupInner>,
}

impl PartialEq for BindGroup {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for BindGroup {}

impl fmt::Debug for BindGroup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("BindGroup")
            .field(&Arc::as_ptr(&self.inner))
            .finish()
    }
}

pub(crate) struct PipelineLayoutInner {
    pub device: Arc<DeviceInner>,
    pub raw: vk::PipelineLayout,
    pub set_remap: Vec<Option<u32>>,
    pub bind_group_layouts: Vec<Option<BindGroupLayout>>,
}

impl Drop for PipelineLayoutInner {
    fn drop(&mut self) {
        if self.raw != vk::PipelineLayout::null() {
            unsafe { self.device.raw.destroy_pipeline_layout(self.raw, None) };
        }
    }
}

#[derive(Clone)]
pub struct PipelineLayout {
    pub(crate) inner: Arc<PipelineLayoutInner>,
}

impl fmt::Debug for PipelineLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("PipelineLayout")
            .field(&Arc::as_ptr(&self.inner))
            .finish()
    }
}

pub(crate) fn compute_set_remap(
    desc: &PipelineLayoutDescriptor<'_>,
    max_sets: u32,
) -> Vec<Option<u32>> {
    if desc.bind_group_layouts.len() <= max_sets as usize {
        return desc
            .bind_group_layouts
            .iter()
            .enumerate()
            .map(|(i, l)| l.map(|_| i as u32))
            .collect();
    }
    let mut next = 0u32;
    desc.bind_group_layouts
        .iter()
        .map(|l| {
            l.map(|_| {
                let s = next;
                next += 1;
                s
            })
        })
        .collect()
}

pub(crate) struct QuerySetInner {
    pub device: Arc<DeviceInner>,
    pub raw: vk::QueryPool,
    pub ty: QueryType,
    pub stat_count: u32,
}

impl Drop for QuerySetInner {
    fn drop(&mut self) {
        if self.raw != vk::QueryPool::null() {
            unsafe { self.device.raw.destroy_query_pool(self.raw, None) };
        }
    }
}

#[derive(Clone)]
pub struct QuerySet {
    pub(crate) inner: Arc<QuerySetInner>,
}

pub(crate) struct BlasInner {
    pub device: Arc<DeviceInner>,
    pub raw: vk::AccelerationStructureKHR,
    pub _buffer: Buffer,
    pub device_address: u64,
}

impl Drop for BlasInner {
    fn drop(&mut self) {
        if self.raw != vk::AccelerationStructureKHR::null()
            && let Some(ext) = self.device.accel.as_ref()
        {
            unsafe { ext.destroy_acceleration_structure(self.raw, None) };
        }
    }
}

#[derive(Clone)]
pub struct Blas {
    pub(crate) inner: Arc<BlasInner>,
}

impl PartialEq for Blas {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Eq for Blas {}

impl Blas {
    pub fn device_address(&self) -> u64 {
        self.inner.device_address
    }

    pub fn prepare_compaction_async(&self, cb: impl FnOnce(Result<usize, ()>) + Send + 'static) {
        cb(Ok(0));
    }

    pub fn ready_for_compaction(&self) -> bool {
        false
    }
}

pub(crate) struct TlasInner {
    pub device: Arc<DeviceInner>,
    pub raw: vk::AccelerationStructureKHR,
    pub _buffer: Buffer,
    pub instances_buffer: Buffer,
    pub slots: Mutex<Vec<Option<TlasInstance>>>,
}

impl Drop for TlasInner {
    fn drop(&mut self) {
        if self.raw != vk::AccelerationStructureKHR::null()
            && let Some(ext) = self.device.accel.as_ref()
        {
            unsafe { ext.destroy_acceleration_structure(self.raw, None) };
        }
    }
}

#[derive(Clone)]
pub struct Tlas {
    pub(crate) inner: Arc<TlasInner>,
    cached_slots: Vec<Option<TlasInstance>>,
}

impl Tlas {
    pub(crate) fn new(inner: Arc<TlasInner>, max_instances: u32) -> Self {
        Self {
            inner,
            cached_slots: vec![None; max_instances as usize],
        }
    }

    pub fn get(&self) -> &[Option<TlasInstance>] {
        &self.cached_slots
    }

    pub fn get_mut_slice(
        &mut self,
        range: impl RangeBounds<usize>,
    ) -> Option<&mut [Option<TlasInstance>]> {
        let len = self.cached_slots.len();
        let start = match range.start_bound() {
            Bound::Included(&s) => s,
            Bound::Excluded(&s) => s.checked_add(1)?,
            Bound::Unbounded => 0,
        };
        let end = match range.end_bound() {
            Bound::Included(&e) => e.checked_add(1)?,
            Bound::Excluded(&e) => e,
            Bound::Unbounded => len,
        };
        self.cached_slots.get_mut(start..end)
    }

    pub(crate) fn sync_to_inner(&self) {
        *self.inner.slots.lock() = self.cached_slots.clone();
    }
}

impl Index<usize> for Tlas {
    type Output = Option<TlasInstance>;

    fn index(&self, index: usize) -> &Self::Output {
        &self.cached_slots[index]
    }
}

impl IndexMut<usize> for Tlas {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        &mut self.cached_slots[index]
    }
}
