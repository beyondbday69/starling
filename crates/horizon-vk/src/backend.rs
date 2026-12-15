//! Raw Vulkan `Instance`, `Adapter`, `Device`, `Queue`, `Surface`, and `SurfaceTexture`.

use std::collections::HashMap;
use std::ffi::{CStr, CString};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::task::{Context, Poll};

use ash::vk;
use gpu_allocator::vulkan::{
    Allocation, AllocationCreateDesc, AllocationScheme, Allocator, AllocatorCreateDesc,
};
use gpu_allocator::{AllocationSizes, MemoryLocation};
use parking_lot::Mutex;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

use crate::commands::{CommandBuffer, CommandEncoder};
use crate::error::{Error, ErrorFilter, ErrorScopeGuard, ErrorState};
use crate::resources::{
    BindGroup, BindGroupInner, BindGroupLayout, BindGroupLayoutInner, Blas, BlasInner, Buffer,
    BufferInner, PipelineLayout, PipelineLayoutInner, QuerySet, QuerySetInner, Sampler,
    SamplerInner, Texture, TextureInner, Tlas, TlasInner, compute_set_remap,
};
use crate::shader::{
    ComputePipeline, RenderPipeline, ShaderModule, create_compute_pipeline, create_render_pipeline,
};
use crate::types::{
    AccelerationStructureGeometryFlags, AdapterInfo, Backend, Backends, BindGroupDescriptor,
    BindGroupLayoutDescriptor, BindingResource, BindingType, BlasGeometrySizeDescriptors,
    BufferBindingType, BufferDescriptor, BufferUsages, CommandEncoderDescriptor,
    CompositeAlphaMode, ComputePipelineDescriptor, CreateBlasDescriptor, CreateTlasDescriptor,
    CurrentSurfaceTexture, DeviceDescriptor, DeviceLostReason, DeviceType, DownlevelCapabilities,
    DownlevelFlags, Extent3d, Features, InstanceDescriptor, InstanceFlags, Limits, MemoryHints,
    PipelineLayoutDescriptor, PollType, PowerPreference, PresentMode, QuerySetDescriptor,
    QueryType, RenderPipelineDescriptor, RequestAdapterError, RequestAdapterOptions,
    RequestDeviceError, SamplerBorderColor, SamplerDescriptor, ShaderModuleDescriptor,
    SubmissionIndex, SurfaceCapabilities, SurfaceColorSpace, SurfaceColorSpaces,
    SurfaceConfiguration, SurfaceFormatCapabilities, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, TextureDescriptor, TextureDimension, TextureFormat,
    TextureFormatFeatureFlags, TextureFormatFeatures, TextureUsages,
};

pub struct Ready<T>(Option<T>);

impl<T> Ready<T> {
    pub(crate) fn new(val: T) -> Self {
        Self(Some(val))
    }
}

impl<T: Unpin> Future for Ready<T> {
    type Output = T;

    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
        Poll::Ready(self.0.take().expect("Ready future polled twice"))
    }
}

pub(crate) struct InstanceInner {
    pub entry: Option<ash::Entry>,
    pub raw: Option<ash::Instance>,
    pub surface_ext: Option<ash::khr::surface::Instance>,
    pub _extensions: Vec<CString>,
}

// SAFETY: `ash::Instance` and function loaders are thread-safe after creation.
unsafe impl Send for InstanceInner {}
unsafe impl Sync for InstanceInner {}

impl Drop for InstanceInner {
    fn drop(&mut self) {
        if let Some(raw) = self.raw.take() {
            unsafe { raw.destroy_instance(None) };
        }
    }
}

#[derive(Clone)]
pub struct Instance {
    pub(crate) inner: Arc<InstanceInner>,
}

impl Instance {
    pub fn new(desc: impl std::borrow::Borrow<InstanceDescriptor>) -> Self {
        let desc = desc.borrow();
        let entry = if let Some(addr) = crate::hal::vulkan::custom_get_instance_proc_addr() {
            // SAFETY: address provided by `set_custom_get_instance_proc_addr` is `vkGetInstanceProcAddr`.
            Some(unsafe {
                ash::Entry::from_static_fn(ash::StaticFn {
                    get_instance_proc_addr: std::mem::transmute::<
                        usize,
                        vk::PFN_vkGetInstanceProcAddr,
                    >(addr),
                })
            })
        } else {
            unsafe { ash::Entry::load() }.ok()
        };

        let Some(entry) = entry else {
            return Self {
                inner: Arc::new(InstanceInner {
                    entry: None,
                    raw: None,
                    surface_ext: None,
                    _extensions: Vec::new(),
                }),
            };
        };

        let api_version = unsafe { entry.try_enumerate_instance_version() }
            .ok()
            .flatten()
            .unwrap_or(vk::API_VERSION_1_0);
        let max_api = api_version.min(vk::API_VERSION_1_3);

        let offered =
            unsafe { entry.enumerate_instance_extension_properties(None) }.unwrap_or_default();
        let has_ext = |name: &CStr| {
            offered
                .iter()
                .any(|p| p.extension_name_as_c_str() == Ok(name))
        };

        let mut ext_names: Vec<CString> = Vec::new();
        let mut push_if_offered = |name: &CStr| {
            if has_ext(name) {
                ext_names.push(name.to_owned());
                true
            } else {
                false
            }
        };

        push_if_offered(ash::khr::surface::NAME);
        push_if_offered(ash::khr::get_physical_device_properties2::NAME);
        push_if_offered(ash::ext::swapchain_colorspace::NAME);
        push_if_offered(ash::khr::android_surface::NAME);
        push_if_offered(ash::khr::wayland_surface::NAME);
        push_if_offered(ash::khr::xlib_surface::NAME);
        push_if_offered(ash::khr::xcb_surface::NAME);
        push_if_offered(ash::khr::win32_surface::NAME);
        push_if_offered(ash::ext::metal_surface::NAME);
        let portability = push_if_offered(ash::khr::portability_enumeration::NAME);
        if desc.flags.contains(InstanceFlags::DEBUG) {
            push_if_offered(ash::ext::debug_utils::NAME);
        }

        let ext_ptrs: Vec<*const std::ffi::c_char> = ext_names.iter().map(|s| s.as_ptr()).collect();
        let app_name = CString::new("Horizon").expect("static cstr");
        let engine_name = CString::new("horizon-vk").expect("static cstr");
        let app_info = vk::ApplicationInfo::default()
            .application_name(&app_name)
            .application_version(1)
            .engine_name(&engine_name)
            .engine_version(1)
            .api_version(max_api);

        let mut create_flags = vk::InstanceCreateFlags::empty();
        if portability {
            create_flags |= vk::InstanceCreateFlags::ENUMERATE_PORTABILITY_KHR;
        }
        let info = vk::InstanceCreateInfo::default()
            .flags(create_flags)
            .application_info(&app_info)
            .enabled_extension_names(&ext_ptrs);

        let raw = unsafe { entry.create_instance(&info, None) }.ok();
        let surface_ext = raw
            .as_ref()
            .map(|inst| ash::khr::surface::Instance::new(&entry, inst));

        Self {
            inner: Arc::new(InstanceInner {
                entry: Some(entry),
                raw,
                surface_ext,
                _extensions: ext_names,
            }),
        }
    }

    pub fn enumerate_adapters(&self, _backends: Backends) -> Ready<Vec<Adapter>> {
        let (Some(raw), Some(entry)) = (self.inner.raw.as_ref(), self.inner.entry.as_ref()) else {
            return Ready::new(Vec::new());
        };
        let phds = unsafe { raw.enumerate_physical_devices() }.unwrap_or_default();
        let adapters = phds
            .into_iter()
            .filter_map(|phd| Adapter::from_physical_device(self.inner.clone(), entry, raw, phd))
            .collect();
        Ready::new(adapters)
    }

    pub fn request_adapter(
        &self,
        opts: &RequestAdapterOptions<'_, '_>,
    ) -> Ready<Result<Adapter, RequestAdapterError>> {
        let mut adapters = self
            .enumerate_adapters(Backends::VULKAN)
            .0
            .take()
            .unwrap_or_default();
        if let Some(surface) = opts.compatible_surface {
            adapters.retain(|a| surface.supports_adapter(a));
        }
        if opts.force_fallback_adapter {
            adapters.retain(|a| a.info.device_type == DeviceType::Cpu);
        }
        adapters.sort_by_key(|a| match opts.power_preference {
            PowerPreference::LowPower => match a.info.device_type {
                DeviceType::IntegratedGpu => 0,
                DeviceType::DiscreteGpu => 1,
                DeviceType::VirtualGpu => 2,
                DeviceType::Other => 3,
                DeviceType::Cpu => 4,
            },
            _ => match a.info.device_type {
                DeviceType::DiscreteGpu => 0,
                DeviceType::IntegratedGpu => 1,
                DeviceType::VirtualGpu => 2,
                DeviceType::Other => 3,
                DeviceType::Cpu => 4,
            },
        });
        match adapters.into_iter().next() {
            Some(adapter) => Ready::new(Ok(adapter)),
            None => Ready::new(Err(RequestAdapterError::NotFound {
                active_backends: Backends::VULKAN,
                requested_backends: Backends::VULKAN,
                supported_backends: Backends::VULKAN,
                no_fallback_backends: Backends::empty(),
                no_adapter_backends: Backends::empty(),
                incompatible_surface_backends: Backends::empty(),
            })),
        }
    }

    pub fn create_surface<'window>(
        &self,
        window: impl HasDisplayHandle + HasWindowHandle + 'window,
    ) -> Result<Surface<'window>, crate::types::RequestDeviceError> {
        let (Some(entry), Some(inst), Some(surf_ext)) = (
            self.inner.entry.as_ref(),
            self.inner.raw.as_ref(),
            self.inner.surface_ext.as_ref(),
        ) else {
            return Err(RequestDeviceError("Vulkan instance not initialized".into()));
        };
        let dpy = window
            .display_handle()
            .map_err(|e| RequestDeviceError(format!("display_handle failed: {e}")))?
            .as_raw();
        let win = window
            .window_handle()
            .map_err(|e| RequestDeviceError(format!("window_handle failed: {e}")))?
            .as_raw();

        let khr_surface = match (dpy, win) {
            (RawDisplayHandle::Wayland(d), RawWindowHandle::Wayland(w)) => {
                let ext = ash::khr::wayland_surface::Instance::new(entry, inst);
                let info = vk::WaylandSurfaceCreateInfoKHR::default()
                    .display(d.display.as_ptr().cast())
                    .surface(w.surface.as_ptr().cast());
                unsafe { ext.create_wayland_surface(&info, None) }
                    .map_err(|e| RequestDeviceError(format!("vkCreateWaylandSurfaceKHR: {e:?}")))?
            }
            (RawDisplayHandle::Xlib(d), RawWindowHandle::Xlib(w)) => {
                let Some(display) = d.display else {
                    return Err(RequestDeviceError("Missing Xlib display pointer".into()));
                };
                let ext = ash::khr::xlib_surface::Instance::new(entry, inst);
                let info = vk::XlibSurfaceCreateInfoKHR::default()
                    .dpy(display.as_ptr().cast())
                    .window(w.window as vk::Window);
                unsafe { ext.create_xlib_surface(&info, None) }
                    .map_err(|e| RequestDeviceError(format!("vkCreateXlibSurfaceKHR: {e:?}")))?
            }
            (RawDisplayHandle::Xcb(d), RawWindowHandle::Xcb(w)) => {
                let Some(connection) = d.connection else {
                    return Err(RequestDeviceError("Missing XCB connection".into()));
                };
                let ext = ash::khr::xcb_surface::Instance::new(entry, inst);
                let info = vk::XcbSurfaceCreateInfoKHR::default()
                    .connection(connection.as_ptr().cast())
                    .window(w.window.get() as vk::xcb_window_t);
                unsafe { ext.create_xcb_surface(&info, None) }
                    .map_err(|e| RequestDeviceError(format!("vkCreateXcbSurfaceKHR: {e:?}")))?
            }
            (_, RawWindowHandle::AndroidNdk(w)) => {
                let ext = ash::khr::android_surface::Instance::new(entry, inst);
                let info = vk::AndroidSurfaceCreateInfoKHR::default()
                    .window(w.a_native_window.as_ptr().cast());
                unsafe { ext.create_android_surface(&info, None) }
                    .map_err(|e| RequestDeviceError(format!("vkCreateAndroidSurfaceKHR: {e:?}")))?
            }
            (_, RawWindowHandle::Win32(w)) => {
                let Some(hinstance) = w.hinstance else {
                    return Err(RequestDeviceError("Missing Win32 HINSTANCE".into()));
                };
                let ext = ash::khr::win32_surface::Instance::new(entry, inst);
                let info = vk::Win32SurfaceCreateInfoKHR::default()
                    .hinstance(hinstance.get() as vk::HINSTANCE)
                    .hwnd(w.hwnd.get() as vk::HWND);
                unsafe { ext.create_win32_surface(&info, None) }
                    .map_err(|e| RequestDeviceError(format!("vkCreateWin32SurfaceKHR: {e:?}")))?
            }
            _ => {
                return Err(RequestDeviceError(
                    "Unsupported window handle for Vulkan surface".into(),
                ));
            }
        };

        Ok(Surface {
            _instance: self.inner.clone(),
            surface_ext: surf_ext.clone(),
            raw: khr_surface,
            swapchain: Mutex::new(None),
            _marker: std::marker::PhantomData,
        })
    }
}

#[derive(Clone)]
pub struct Adapter {
    pub(crate) instance: Arc<InstanceInner>,
    pub(crate) physical_device: vk::PhysicalDevice,
    pub(crate) queue_family: u32,
    pub(crate) props: vk::PhysicalDeviceProperties,
    pub(crate) info: AdapterInfo,
    pub(crate) features: Features,
    pub(crate) limits: Limits,
    pub(crate) downlevel: DownlevelCapabilities,
    pub(crate) device_extensions: Vec<CString>,
    pub(crate) has_depth_clip: bool,
    pub(crate) _has_independent_blend: bool,
}

unsafe impl Send for Adapter {}
unsafe impl Sync for Adapter {}

impl Adapter {
    fn from_physical_device(
        instance: Arc<InstanceInner>,
        _entry: &ash::Entry,
        raw: &ash::Instance,
        phd: vk::PhysicalDevice,
    ) -> Option<Self> {
        let props = unsafe { raw.get_physical_device_properties(phd) };
        let qfams = unsafe { raw.get_physical_device_queue_family_properties(phd) };
        let queue_family = qfams
            .iter()
            .position(|q| {
                q.queue_flags
                    .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
            })
            .or_else(|| {
                qfams
                    .iter()
                    .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            })? as u32;

        let exts = unsafe { raw.enumerate_device_extension_properties(phd) }.unwrap_or_default();
        let has_ext = |name: &CStr| exts.iter().any(|e| e.extension_name_as_c_str() == Ok(name));
        let device_extensions: Vec<CString> = exts
            .iter()
            .filter_map(|e| e.extension_name_as_c_str().ok().map(ToOwned::to_owned))
            .collect();

        let vk_feats = unsafe { raw.get_physical_device_features(phd) };
        let mut vk12_feats = vk::PhysicalDeviceVulkan12Features::default();
        let mut accel_feats = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default();
        let mut rq_feats = vk::PhysicalDeviceRayQueryFeaturesKHR::default();
        let mut depth_clip_feats = vk::PhysicalDeviceDepthClipEnableFeaturesEXT::default();
        if props.api_version >= vk::API_VERSION_1_1 {
            let mut feats2 = vk::PhysicalDeviceFeatures2::default()
                .push_next(&mut vk12_feats)
                .push_next(&mut accel_feats)
                .push_next(&mut rq_feats)
                .push_next(&mut depth_clip_feats);
            unsafe { raw.get_physical_device_features2(phd, &mut feats2) };
        }

        let mut subgroup_props = vk::PhysicalDeviceSubgroupProperties::default();
        let mut driver_props = vk::PhysicalDeviceDriverProperties::default();
        if props.api_version >= vk::API_VERSION_1_1 {
            let mut props2 = vk::PhysicalDeviceProperties2::default()
                .push_next(&mut subgroup_props)
                .push_next(&mut driver_props);
            unsafe { raw.get_physical_device_properties2(phd, &mut props2) };
        }

        let device_type = match props.device_type {
            vk::PhysicalDeviceType::DISCRETE_GPU => DeviceType::DiscreteGpu,
            vk::PhysicalDeviceType::INTEGRATED_GPU => DeviceType::IntegratedGpu,
            vk::PhysicalDeviceType::VIRTUAL_GPU => DeviceType::VirtualGpu,
            vk::PhysicalDeviceType::CPU => DeviceType::Cpu,
            _ => DeviceType::Other,
        };
        let name = unsafe { CStr::from_ptr(props.device_name.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        let driver = if driver_props.driver_name[0] != 0 {
            unsafe { CStr::from_ptr(driver_props.driver_name.as_ptr()) }
                .to_string_lossy()
                .into_owned()
        } else {
            String::new()
        };
        let driver_info = if driver_props.driver_info[0] != 0 {
            unsafe { CStr::from_ptr(driver_props.driver_info.as_ptr()) }
                .to_string_lossy()
                .into_owned()
        } else {
            String::new()
        };

        let mut features = Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES
            | Features::TEXTURE_FORMAT_16BIT_NORM
            | Features::RG11B10UFLOAT_RENDERABLE
            | Features::FLOAT32_FILTERABLE
            | Features::FLOAT32_BLENDABLE
            | Features::CLEAR_TEXTURE
            | Features::TEXTURE_ATOMIC
            | Features::MAPPABLE_PRIMARY_BUFFERS;
        if props.limits.timestamp_compute_and_graphics != 0
            || qfams[queue_family as usize].timestamp_valid_bits > 0
        {
            features |= Features::TIMESTAMP_QUERY
                | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
                | Features::TIMESTAMP_QUERY_INSIDE_PASSES;
        }
        if vk_feats.pipeline_statistics_query != 0 {
            features |= Features::PIPELINE_STATISTICS_QUERY;
        }
        if vk_feats.draw_indirect_first_instance != 0 {
            features |= Features::INDIRECT_FIRST_INSTANCE;
        }
        if vk12_feats.draw_indirect_count != 0 || has_ext(ash::khr::draw_indirect_count::NAME) {
            features |= Features::MULTI_DRAW_INDIRECT_COUNT;
        }
        if vk_feats.vertex_pipeline_stores_and_atomics != 0 {
            features |= Features::VERTEX_WRITABLE_STORAGE;
        }
        if depth_clip_feats.depth_clip_enable != 0 && has_ext(ash::ext::depth_clip_enable::NAME) {
            features |= Features::DEPTH_CLIP_CONTROL;
        }
        if subgroup_props.subgroup_size > 0 {
            features |= Features::SUBGROUP;
        }
        let has_rq = has_ext(ash::khr::deferred_host_operations::NAME)
            && has_ext(ash::khr::acceleration_structure::NAME)
            && has_ext(ash::khr::buffer_device_address::NAME)
            && has_ext(ash::khr::ray_query::NAME)
            && accel_feats.acceleration_structure != 0
            && rq_feats.ray_query != 0;
        if has_rq {
            features |= Features::EXPERIMENTAL_RAY_QUERY;
        }

        let limits = Limits {
            max_texture_dimension_1d: props.limits.max_image_dimension1_d,
            max_texture_dimension_2d: props.limits.max_image_dimension2_d,
            max_texture_dimension_3d: props.limits.max_image_dimension3_d,
            max_texture_array_layers: props.limits.max_image_array_layers,
            max_bind_groups: props.limits.max_bound_descriptor_sets.max(4),
            max_bindings_per_bind_group: 1000,
            max_dynamic_uniform_buffers_per_pipeline_layout: props
                .limits
                .max_descriptor_set_uniform_buffers_dynamic,
            max_dynamic_storage_buffers_per_pipeline_layout: props
                .limits
                .max_descriptor_set_storage_buffers_dynamic,
            max_sampled_textures_per_shader_stage: props
                .limits
                .max_per_stage_descriptor_sampled_images,
            max_samplers_per_shader_stage: props.limits.max_per_stage_descriptor_samplers,
            max_storage_buffers_per_shader_stage: props
                .limits
                .max_per_stage_descriptor_storage_buffers,
            max_storage_textures_per_shader_stage: props
                .limits
                .max_per_stage_descriptor_storage_images,
            max_uniform_buffers_per_shader_stage: props
                .limits
                .max_per_stage_descriptor_uniform_buffers,
            max_uniform_buffer_binding_size: props.limits.max_uniform_buffer_range,
            max_storage_buffer_binding_size: u64::from(
                props.limits.max_storage_buffer_range.min(1 << 30),
            ),
            max_buffer_size: 2 << 30,
            min_uniform_buffer_offset_alignment: props.limits.min_uniform_buffer_offset_alignment
                as u32,
            min_storage_buffer_offset_alignment: props.limits.min_storage_buffer_offset_alignment
                as u32,
            max_vertex_buffers: props.limits.max_vertex_input_bindings,
            max_vertex_attributes: props.limits.max_vertex_input_attributes,
            max_vertex_buffer_array_stride: props.limits.max_vertex_input_binding_stride,
            max_color_attachments: props.limits.max_color_attachments.min(8),
            max_color_attachment_bytes_per_sample: 128,
            max_compute_workgroup_storage_size: props.limits.max_compute_shared_memory_size,
            max_compute_invocations_per_workgroup: props.limits.max_compute_work_group_invocations,
            max_compute_workgroup_size_x: props.limits.max_compute_work_group_size[0],
            max_compute_workgroup_size_y: props.limits.max_compute_work_group_size[1],
            max_compute_workgroup_size_z: props.limits.max_compute_work_group_size[2],
            max_compute_workgroups_per_dimension: props.limits.max_compute_work_group_count[0],
            max_inter_stage_shader_variables: (props
                .limits
                .max_vertex_output_components
                .min(props.limits.max_fragment_input_components)
                / 4)
            .max(15),
        };

        let mut downlevel = DownlevelFlags::COMPUTE_SHADERS | DownlevelFlags::INDIRECT_EXECUTION;
        if vk_feats.fragment_stores_and_atomics != 0 {
            downlevel |= DownlevelFlags::FRAGMENT_WRITABLE_STORAGE;
        }
        if vk_feats.independent_blend != 0 {
            downlevel |= DownlevelFlags::INDEPENDENT_BLEND;
        }
        if vk_feats.vertex_pipeline_stores_and_atomics != 0 {
            downlevel |= DownlevelFlags::VERTEX_STORAGE;
        }

        let info = AdapterInfo {
            name,
            vendor: props.vendor_id,
            device: props.device_id,
            device_type,
            device_pci_bus_id: String::new(),
            driver,
            driver_info,
            backend: Backend::Vulkan,
            subgroup_min_size: subgroup_props.subgroup_size.max(4),
            subgroup_max_size: subgroup_props.subgroup_size.max(64),
            transient_saves_memory: None,
            limit_bucket: None,
        };

        Some(Self {
            instance,
            physical_device: phd,
            queue_family,
            props,
            info,
            features,
            limits,
            downlevel: DownlevelCapabilities { flags: downlevel },
            device_extensions,
            has_depth_clip: depth_clip_feats.depth_clip_enable != 0,
            _has_independent_blend: vk_feats.independent_blend != 0,
        })
    }

    pub fn get_info(&self) -> AdapterInfo {
        self.info.clone()
    }

    pub fn features(&self) -> Features {
        self.features
    }

    pub fn limits(&self) -> Limits {
        self.limits.clone()
    }

    pub fn get_downlevel_capabilities(&self) -> DownlevelCapabilities {
        self.downlevel.clone()
    }

    pub fn get_texture_format_features(&self, format: TextureFormat) -> TextureFormatFeatures {
        let Some(raw) = self.instance.raw.as_ref() else {
            return format.guaranteed_format_features(self.features);
        };
        let props = unsafe {
            raw.get_physical_device_format_properties(self.physical_device, format.to_vk())
        };
        let f = props.optimal_tiling_features;
        let mut usages = TextureUsages::empty();
        let mut flags = TextureFormatFeatureFlags::empty();
        if f.contains(vk::FormatFeatureFlags::TRANSFER_SRC) {
            usages |= TextureUsages::COPY_SRC;
        }
        if f.contains(vk::FormatFeatureFlags::TRANSFER_DST) {
            usages |= TextureUsages::COPY_DST;
        }
        if f.contains(vk::FormatFeatureFlags::SAMPLED_IMAGE) {
            usages |= TextureUsages::TEXTURE_BINDING;
        }
        if f.contains(vk::FormatFeatureFlags::SAMPLED_IMAGE_FILTER_LINEAR) {
            flags |= TextureFormatFeatureFlags::FILTERABLE;
        }
        if f.contains(vk::FormatFeatureFlags::COLOR_ATTACHMENT)
            || f.contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT)
        {
            usages |= TextureUsages::RENDER_ATTACHMENT;
        }
        if f.contains(vk::FormatFeatureFlags::COLOR_ATTACHMENT_BLEND) {
            flags |= TextureFormatFeatureFlags::BLENDABLE;
        }
        if f.contains(vk::FormatFeatureFlags::STORAGE_IMAGE) {
            usages |= TextureUsages::STORAGE_BINDING;
            flags |= TextureFormatFeatureFlags::STORAGE_READ_ONLY
                | TextureFormatFeatureFlags::STORAGE_WRITE_ONLY
                | TextureFormatFeatureFlags::STORAGE_READ_WRITE;
        }
        if f.contains(vk::FormatFeatureFlags::STORAGE_IMAGE_ATOMIC) {
            usages |= TextureUsages::STORAGE_ATOMIC;
            flags |= TextureFormatFeatureFlags::STORAGE_ATOMIC;
        }
        TextureFormatFeatures {
            allowed_usages: usages,
            flags,
        }
    }

    pub fn has_device_extension(&self, name: &CStr) -> bool {
        self.device_extensions.iter().any(|e| e.as_c_str() == name)
    }

    pub fn raw_physical_device(&self) -> vk::PhysicalDevice {
        self.physical_device
    }

    pub fn raw_instance(&self) -> Option<&ash::Instance> {
        self.instance.raw.as_ref()
    }

    pub fn request_device(
        &self,
        desc: &DeviceDescriptor<'_>,
    ) -> Ready<Result<(Device, Queue), RequestDeviceError>> {
        Ready::new(self.open_device_impl(desc, &[]))
    }

    pub fn open_with_extra_extensions(
        &self,
        desc: &DeviceDescriptor<'_>,
        extra: &[&CStr],
    ) -> Result<(Device, Queue), RequestDeviceError> {
        self.open_device_impl(desc, extra)
    }

    fn open_device_impl(
        &self,
        desc: &DeviceDescriptor<'_>,
        extra_extensions: &[&CStr],
    ) -> Result<(Device, Queue), RequestDeviceError> {
        let (Some(inst), Some(entry)) = (self.instance.raw.as_ref(), self.instance.entry.as_ref())
        else {
            return Err(RequestDeviceError("Vulkan instance missing".into()));
        };

        let mut enabled_exts: Vec<&CStr> = Vec::new();
        if self.has_device_extension(ash::khr::swapchain::NAME) {
            enabled_exts.push(ash::khr::swapchain::NAME);
        }
        if self.has_device_extension(ash::khr::draw_indirect_count::NAME) {
            enabled_exts.push(ash::khr::draw_indirect_count::NAME);
        }
        if self.has_device_extension(ash::ext::hdr_metadata::NAME) {
            enabled_exts.push(ash::ext::hdr_metadata::NAME);
        }
        if self.has_device_extension(ash::ext::depth_clip_enable::NAME) {
            enabled_exts.push(ash::ext::depth_clip_enable::NAME);
        }
        if self.has_device_extension(ash::khr::portability_subset::NAME) {
            enabled_exts.push(ash::khr::portability_subset::NAME);
        }
        let want_rq = desc
            .required_features
            .contains(Features::EXPERIMENTAL_RAY_QUERY)
            && desc.experimental_features.is_enabled()
            && self.features.contains(Features::EXPERIMENTAL_RAY_QUERY);
        if want_rq {
            enabled_exts.push(ash::khr::deferred_host_operations::NAME);
            enabled_exts.push(ash::khr::acceleration_structure::NAME);
            enabled_exts.push(ash::khr::buffer_device_address::NAME);
            enabled_exts.push(ash::khr::ray_query::NAME);
        }
        for &e in extra_extensions {
            if self.has_device_extension(e) && !enabled_exts.contains(&e) {
                enabled_exts.push(e);
            }
        }
        let ext_ptrs: Vec<*const std::ffi::c_char> =
            enabled_exts.iter().map(|s| s.as_ptr()).collect();

        let offered = unsafe { inst.get_physical_device_features(self.physical_device) };
        let core_feats = vk::PhysicalDeviceFeatures {
            independent_blend: offered.independent_blend,
            multi_draw_indirect: offered.multi_draw_indirect,
            draw_indirect_first_instance: offered.draw_indirect_first_instance,
            depth_clamp: offered.depth_clamp,
            depth_bias_clamp: offered.depth_bias_clamp,
            fill_mode_non_solid: offered.fill_mode_non_solid,
            sampler_anisotropy: offered.sampler_anisotropy,
            fragment_stores_and_atomics: offered.fragment_stores_and_atomics,
            vertex_pipeline_stores_and_atomics: offered.vertex_pipeline_stores_and_atomics,
            pipeline_statistics_query: offered.pipeline_statistics_query,
            shader_image_gather_extended: offered.shader_image_gather_extended,
            shader_storage_image_extended_formats: offered.shader_storage_image_extended_formats,
            shader_storage_image_read_without_format: offered
                .shader_storage_image_read_without_format,
            shader_storage_image_write_without_format: offered
                .shader_storage_image_write_without_format,
            image_cube_array: offered.image_cube_array,
            logic_op: offered.logic_op,
            dual_src_blend: offered.dual_src_blend,
            shader_clip_distance: offered.shader_clip_distance,
            shader_cull_distance: offered.shader_cull_distance,
            texture_compression_bc: offered.texture_compression_bc,
            texture_compression_etc2: offered.texture_compression_etc2,
            texture_compression_astc_ldr: offered.texture_compression_astc_ldr,
            ..Default::default()
        };

        let priorities = [1.0f32];
        let queue_info = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(self.queue_family)
            .queue_priorities(&priorities)];

        let mut bda_feats =
            vk::PhysicalDeviceBufferDeviceAddressFeatures::default().buffer_device_address(true);
        let mut accel_feats = vk::PhysicalDeviceAccelerationStructureFeaturesKHR::default()
            .acceleration_structure(true);
        let mut rq_feats = vk::PhysicalDeviceRayQueryFeaturesKHR::default().ray_query(true);
        let mut depth_clip_feats =
            vk::PhysicalDeviceDepthClipEnableFeaturesEXT::default().depth_clip_enable(true);

        let mut dev_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_info)
            .enabled_extension_names(&ext_ptrs)
            .enabled_features(&core_feats);
        if self.has_depth_clip && enabled_exts.contains(&ash::ext::depth_clip_enable::NAME) {
            dev_info = dev_info.push_next(&mut depth_clip_feats);
        }
        if want_rq {
            dev_info = dev_info
                .push_next(&mut bda_feats)
                .push_next(&mut accel_feats)
                .push_next(&mut rq_feats);
        }

        let raw_device = unsafe { inst.create_device(self.physical_device, &dev_info, None) }
            .map_err(|e| RequestDeviceError(format!("vkCreateDevice: {e:?}")))?;
        let raw_queue = unsafe { raw_device.get_device_queue(self.queue_family, 0) };

        let alloc_sizes = match desc.memory_hints {
            MemoryHints::MemoryUsage => AllocationSizes::new(64 << 20, 16 << 20),
            MemoryHints::Performance => AllocationSizes::default(),
        };
        let allocator = Allocator::new(&AllocatorCreateDesc {
            instance: inst.clone(),
            device: raw_device.clone(),
            physical_device: self.physical_device,
            debug_settings: Default::default(),
            buffer_device_address: want_rq,
            allocation_sizes: alloc_sizes,
        })
        .map_err(|e| RequestDeviceError(format!("gpu-allocator init: {e}")))?;

        let empty_set_layout = unsafe {
            raw_device
                .create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default(), None)
        }
        .map_err(|e| RequestDeviceError(format!("vkCreateDescriptorSetLayout: {e:?}")))?;
        let empty_pipeline_layout_raw = unsafe {
            raw_device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)
        }
        .map_err(|e| RequestDeviceError(format!("vkCreatePipelineLayout: {e:?}")))?;

        let pipeline_cache = if crate::hal::vulkan::disk_cache::enabled() {
            let seed = crate::hal::vulkan::disk_cache::seed(&self.props);
            seed.as_deref()
                .and_then(|blob| {
                    let info = vk::PipelineCacheCreateInfo::default().initial_data(blob);
                    unsafe { raw_device.create_pipeline_cache(&info, None) }.ok()
                })
                .or_else(|| {
                    unsafe {
                        raw_device
                            .create_pipeline_cache(&vk::PipelineCacheCreateInfo::default(), None)
                    }
                    .ok()
                })
                .unwrap_or(vk::PipelineCache::null())
        } else {
            unsafe {
                raw_device.create_pipeline_cache(&vk::PipelineCacheCreateInfo::default(), None)
            }
            .unwrap_or(vk::PipelineCache::null())
        };

        let mut spv_flags = naga::back::spv::WriterFlags::FORCE_POINT_SIZE;
        if self.props.vendor_id != 0x5143 {
            spv_flags |= naga::back::spv::WriterFlags::LABEL_VARYINGS;
        }
        let spv_options = naga::back::spv::Options {
            lang_version: if want_rq {
                (1, 4)
            } else if self.props.api_version >= vk::API_VERSION_1_1 {
                (1, 3)
            } else {
                (1, 0)
            },
            flags: spv_flags,
            // Leave `capabilities: None` so naga emits the exact SPIR-V capabilities each shader
            // needs (subgroups, storage image extended formats, ray query, image query).
            capabilities: None,
            ..Default::default()
        };

        let accel =
            want_rq.then(|| ash::khr::acceleration_structure::Device::new(inst, &raw_device));
        let draw_indirect_count = enabled_exts
            .contains(&ash::khr::draw_indirect_count::NAME)
            .then(|| ash::khr::draw_indirect_count::Device::new(inst, &raw_device));
        let swapchain_ext = enabled_exts
            .contains(&ash::khr::swapchain::NAME)
            .then(|| ash::khr::swapchain::Device::new(inst, &raw_device));
        let hdr_metadata_ext = enabled_exts
            .contains(&ash::ext::hdr_metadata::NAME)
            .then(|| ash::ext::hdr_metadata::Device::new(inst, &raw_device));

        let enabled_extension_names = enabled_exts.iter().map(|s| (*s).to_owned()).collect();
        let inner = Arc::new(DeviceInner {
            instance: self.instance.clone(),
            entry: entry.clone(),
            physical_device: self.physical_device,
            raw: raw_device,
            queue: Mutex::new(raw_queue),
            queue_family: self.queue_family,
            props: self.props,
            info: self.info.clone(),
            features: desc.required_features & self.features,
            limits: desc.required_limits.clone(),
            allocator: Mutex::new(Some(allocator)),
            descriptor_pools: Mutex::new(Vec::new()),
            command_pools: Mutex::new(Vec::new()),
            compatible_rps: Mutex::new(HashMap::new()),
            exact_rps: Mutex::new(HashMap::new()),
            framebuffers: Mutex::new(HashMap::new()),
            empty_set_layout,
            empty_pipeline_layout_raw,
            pipeline_cache,
            spv_options,
            errors: Arc::new(Mutex::new(ErrorState::default())),
            next_submission: AtomicU64::new(1),
            in_flight: Mutex::new(Vec::new()),
            pending_maps: Mutex::new(Vec::new()),
            work_done_cbs: Mutex::new(Vec::new()),
            lost_cb: Mutex::new(None),
            device_lost: AtomicBool::new(false),
            accel,
            draw_indirect_count,
            swapchain_ext,
            hdr_metadata_ext,
            enabled_extension_names,
        });
        crate::hal::vulkan::disk_cache::register(&inner);
        Ok((
            Device {
                inner: inner.clone(),
            },
            Queue { inner },
        ))
    }
}

type RpKey = (Vec<Option<TextureFormat>>, Option<TextureFormat>, u32);
type ExactRpKey = (
    Vec<(Option<TextureFormat>, vk::ImageLayout, bool, bool)>,
    Option<(TextureFormat, vk::ImageLayout, bool, bool)>,
);
type FbKey = (vk::RenderPass, Vec<vk::ImageView>, u32, u32);

pub(crate) struct InFlight {
    pub index: SubmissionIndex,
    pub fence: vk::Fence,
    pub _buffers: Vec<CommandBuffer>,
    pub map_callbacks: Vec<Box<dyn FnOnce() + Send>>,
    pub work_callbacks: Vec<Box<dyn FnOnce() + Send>>,
}

pub(crate) struct DeviceInner {
    pub instance: Arc<InstanceInner>,
    pub entry: ash::Entry,
    pub physical_device: vk::PhysicalDevice,
    pub raw: ash::Device,
    pub queue: Mutex<vk::Queue>,
    pub queue_family: u32,
    pub props: vk::PhysicalDeviceProperties,
    pub info: AdapterInfo,
    pub features: Features,
    pub limits: Limits,
    pub allocator: Mutex<Option<Allocator>>,
    pub descriptor_pools: Mutex<Vec<vk::DescriptorPool>>,
    pub command_pools: Mutex<Vec<vk::CommandPool>>,
    pub compatible_rps: Mutex<HashMap<RpKey, vk::RenderPass>>,
    pub exact_rps: Mutex<HashMap<ExactRpKey, vk::RenderPass>>,
    pub framebuffers: Mutex<HashMap<FbKey, vk::Framebuffer>>,
    pub empty_set_layout: vk::DescriptorSetLayout,
    pub empty_pipeline_layout_raw: vk::PipelineLayout,
    pub pipeline_cache: vk::PipelineCache,
    pub spv_options: naga::back::spv::Options<'static>,
    pub errors: Arc<Mutex<ErrorState>>,
    pub next_submission: AtomicU64,
    pub in_flight: Mutex<Vec<InFlight>>,
    pub pending_maps: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
    pub work_done_cbs: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
    pub lost_cb: Mutex<Option<Box<dyn Fn(DeviceLostReason, String) + Send + Sync>>>,
    pub device_lost: AtomicBool,
    pub accel: Option<ash::khr::acceleration_structure::Device>,
    pub draw_indirect_count: Option<ash::khr::draw_indirect_count::Device>,
    pub swapchain_ext: Option<ash::khr::swapchain::Device>,
    pub hdr_metadata_ext: Option<ash::ext::hdr_metadata::Device>,
    pub enabled_extension_names: Vec<CString>,
}

unsafe impl Send for DeviceInner {}
unsafe impl Sync for DeviceInner {}

impl Drop for DeviceInner {
    fn drop(&mut self) {
        unsafe {
            let _ = self.raw.device_wait_idle();
            for inflight in self.in_flight.get_mut().drain(..) {
                self.raw.destroy_fence(inflight.fence, None);
            }
            for (_, fb) in self.framebuffers.get_mut().drain() {
                self.raw.destroy_framebuffer(fb, None);
            }
            for (_, rp) in self.compatible_rps.get_mut().drain() {
                self.raw.destroy_render_pass(rp, None);
            }
            for (_, rp) in self.exact_rps.get_mut().drain() {
                self.raw.destroy_render_pass(rp, None);
            }
            for pool in self.descriptor_pools.get_mut().drain(..) {
                self.raw.destroy_descriptor_pool(pool, None);
            }
            for pool in self.command_pools.get_mut().drain(..) {
                self.raw.destroy_command_pool(pool, None);
            }
            if self.empty_pipeline_layout_raw != vk::PipelineLayout::null() {
                self.raw
                    .destroy_pipeline_layout(self.empty_pipeline_layout_raw, None);
            }
            if self.empty_set_layout != vk::DescriptorSetLayout::null() {
                self.raw
                    .destroy_descriptor_set_layout(self.empty_set_layout, None);
            }
            if self.pipeline_cache != vk::PipelineCache::null() {
                self.raw.destroy_pipeline_cache(self.pipeline_cache, None);
            }
            drop(self.allocator.get_mut().take());
            self.raw.destroy_device(None);
        }
    }
}

impl DeviceInner {
    pub(crate) fn free_allocation(&self, alloc: Allocation) {
        if let Some(allocator) = self.allocator.lock().as_mut() {
            let _ = allocator.free(alloc);
        }
    }

    pub(crate) fn allocate_command_buffer(&self) -> (vk::CommandPool, vk::CommandBuffer) {
        let pool = self.command_pools.lock().pop().unwrap_or_else(|| {
            let info = vk::CommandPoolCreateInfo::default()
                .queue_family_index(self.queue_family)
                .flags(vk::CommandPoolCreateFlags::TRANSIENT);
            unsafe { self.raw.create_command_pool(&info, None) }.unwrap_or(vk::CommandPool::null())
        });
        if pool == vk::CommandPool::null() {
            return (vk::CommandPool::null(), vk::CommandBuffer::null());
        }
        let alloc_info = vk::CommandBufferAllocateInfo::default()
            .command_pool(pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        let cmd = unsafe { self.raw.allocate_command_buffers(&alloc_info) }
            .ok()
            .and_then(|v| v.into_iter().next())
            .unwrap_or(vk::CommandBuffer::null());
        (pool, cmd)
    }

    pub(crate) fn recycle_command_pool(&self, pool: vk::CommandPool) {
        let _ = unsafe {
            self.raw
                .reset_command_pool(pool, vk::CommandPoolResetFlags::empty())
        };
        self.command_pools.lock().push(pool);
    }

    pub(crate) fn allocate_descriptor_set(
        &self,
        layout: vk::DescriptorSetLayout,
    ) -> Result<(vk::DescriptorPool, vk::DescriptorSet), String> {
        let mut pools = self.descriptor_pools.lock();
        if let Some(&pool) = pools.last() {
            let layouts = [layout];
            let info = vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(pool)
                .set_layouts(&layouts);
            if let Ok(sets) = unsafe { self.raw.allocate_descriptor_sets(&info) } {
                return Ok((pool, sets[0]));
            }
        }
        let sizes = [
            vk::DescriptorPoolSize {
                ty: vk::DescriptorType::UNIFORM_BUFFER,
                descriptor_count: 512,
            },
            vk::DescriptorPoolSize {
                ty: vk::DescriptorType::STORAGE_BUFFER,
                descriptor_count: 512,
            },
            vk::DescriptorPoolSize {
                ty: vk::DescriptorType::SAMPLED_IMAGE,
                descriptor_count: 2048,
            },
            vk::DescriptorPoolSize {
                ty: vk::DescriptorType::SAMPLER,
                descriptor_count: 1024,
            },
            vk::DescriptorPoolSize {
                ty: vk::DescriptorType::STORAGE_IMAGE,
                descriptor_count: 512,
            },
        ];
        let pool_info = vk::DescriptorPoolCreateInfo::default()
            .flags(vk::DescriptorPoolCreateFlags::FREE_DESCRIPTOR_SET)
            .max_sets(1024)
            .pool_sizes(&sizes);
        let pool = unsafe { self.raw.create_descriptor_pool(&pool_info, None) }
            .map_err(|e| format!("vkCreateDescriptorPool: {e:?}"))?;
        pools.push(pool);
        let layouts = [layout];
        let info = vk::DescriptorSetAllocateInfo::default()
            .descriptor_pool(pool)
            .set_layouts(&layouts);
        let sets = unsafe { self.raw.allocate_descriptor_sets(&info) }
            .map_err(|e| format!("vkAllocateDescriptorSets: {e:?}"))?;
        Ok((pool, sets[0]))
    }

    pub(crate) fn free_descriptor_set(&self, pool: vk::DescriptorPool, set: vk::DescriptorSet) {
        let _guard = self.descriptor_pools.lock();
        let _ = unsafe { self.raw.free_descriptor_sets(pool, &[set]) };
    }

    pub(crate) fn empty_pipeline_layout(&self) -> PipelineLayout {
        let info = vk::PipelineLayoutCreateInfo::default();
        let raw = unsafe { self.raw.create_pipeline_layout(&info, None) }
            .unwrap_or(vk::PipelineLayout::null());
        PipelineLayout {
            inner: Arc::new(PipelineLayoutInner {
                device: self.self_arc(),
                raw,
                set_remap: Vec::new(),
                bind_group_layouts: Vec::new(),
            }),
        }
    }

    fn self_arc(&self) -> Arc<DeviceInner> {
        // SAFETY: only called from live `Device`/`Adapter` methods where `Arc` exists cleanly.
        unsafe {
            Arc::increment_strong_count(self);
            Arc::from_raw(self)
        }
    }

    pub(crate) fn enqueue_map_callback(&self, cb: Box<dyn FnOnce() + Send>) {
        self.pending_maps.lock().push(cb);
    }

    pub(crate) fn create_scratch_buffer(&self, size: u64) -> Buffer {
        let device = Device {
            inner: self.self_arc(),
        };
        device.create_buffer(&BufferDescriptor {
            label: Some("AS scratch"),
            size: size.max(256),
            usage: BufferUsages::STORAGE | BufferUsages::BLAS_INPUT,
            mapped_at_creation: false,
        })
    }

    pub(crate) fn get_compatible_render_pass(
        &self,
        colors: &[Option<TextureFormat>],
        depth: Option<TextureFormat>,
        samples: vk::SampleCountFlags,
    ) -> Result<vk::RenderPass, String> {
        let key: RpKey = (colors.to_vec(), depth, samples.as_raw());
        if let Some(&rp) = self.compatible_rps.lock().get(&key) {
            return Ok(rp);
        }
        let ops: Vec<vk::ImageLayout> = colors
            .iter()
            .map(|c| {
                if c.is_some() {
                    vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL
                } else {
                    vk::ImageLayout::UNDEFINED
                }
            })
            .collect();
        let flags: Vec<(bool, bool)> = colors.iter().map(|_| (false, true)).collect();
        let depth_spec = depth.map(|f| {
            (
                f,
                vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                false,
                true,
            )
        });
        let rp = build_render_pass(&self.raw, colors, &ops, &flags, depth_spec)?;
        self.compatible_rps.lock().insert(key, rp);
        Ok(rp)
    }

    pub(crate) fn get_render_pass(
        &self,
        colors: &[Option<TextureFormat>],
        initials: &[vk::ImageLayout],
        ops: &[(bool, bool)],
        depth: Option<(TextureFormat, vk::ImageLayout, bool, bool)>,
    ) -> Result<vk::RenderPass, String> {
        let key: ExactRpKey = (
            colors
                .iter()
                .zip(initials)
                .zip(ops)
                .map(|((&fmt, &init), &(clear, store))| (fmt, init, clear, store))
                .collect(),
            depth,
        );
        if let Some(&rp) = self.exact_rps.lock().get(&key) {
            return Ok(rp);
        }
        let rp = build_render_pass(&self.raw, colors, initials, ops, depth)?;
        self.exact_rps.lock().insert(key, rp);
        Ok(rp)
    }

    pub(crate) fn get_or_create_framebuffer(
        &self,
        rp: vk::RenderPass,
        views: &[vk::ImageView],
        width: u32,
        height: u32,
    ) -> Result<vk::Framebuffer, String> {
        let key: FbKey = (rp, views.to_vec(), width, height);
        let mut fbs = self.framebuffers.lock();
        if let Some(&fb) = fbs.get(&key) {
            return Ok(fb);
        }
        if fbs.len() > 256 {
            for (_, old) in fbs.drain() {
                unsafe { self.raw.destroy_framebuffer(old, None) };
            }
        }
        let info = vk::FramebufferCreateInfo::default()
            .render_pass(rp)
            .attachments(views)
            .width(width)
            .height(height)
            .layers(1);
        let fb = unsafe { self.raw.create_framebuffer(&info, None) }
            .map_err(|e| format!("vkCreateFramebuffer: {e:?}"))?;
        fbs.insert(key, fb);
        Ok(fb)
    }

    pub(crate) fn submit_one_shot(&self, record: impl FnOnce(vk::CommandBuffer)) {
        let (pool, cmd) = self.allocate_command_buffer();
        if cmd == vk::CommandBuffer::null() {
            return;
        }
        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        let _ = unsafe { self.raw.begin_command_buffer(cmd, &begin) };
        record(cmd);
        let _ = unsafe { self.raw.end_command_buffer(cmd) };
        let cmds = [cmd];
        let submit = vk::SubmitInfo::default().command_buffers(&cmds);
        let fence = unsafe { self.raw.create_fence(&vk::FenceCreateInfo::default(), None) }
            .unwrap_or(vk::Fence::null());
        {
            let q = self.queue.lock();
            let _ = unsafe { self.raw.queue_submit(*q, &[submit], fence) };
        }
        if fence != vk::Fence::null() {
            let _ = unsafe { self.raw.wait_for_fences(&[fence], true, u64::MAX) };
            unsafe { self.raw.destroy_fence(fence, None) };
        }
        self.recycle_command_pool(pool);
    }

    fn flush_completed_fences(&self) {
        let mut completed = Vec::new();
        {
            let mut list = self.in_flight.lock();
            let mut i = 0;
            while i < list.len() {
                let done = unsafe { self.raw.get_fence_status(list[i].fence) }.unwrap_or(true);
                if done {
                    completed.push(list.remove(i));
                } else {
                    i += 1;
                }
            }
        }
        for mut item in completed {
            unsafe { self.raw.destroy_fence(item.fence, None) };
            for cb in item.map_callbacks.drain(..) {
                cb();
            }
            for cb in item.work_callbacks.drain(..) {
                cb();
            }
        }
        let orphan_maps: Vec<_> = self.pending_maps.lock().drain(..).collect();
        for cb in orphan_maps {
            cb();
        }
    }
}

fn build_render_pass(
    raw: &ash::Device,
    colors: &[Option<TextureFormat>],
    initials: &[vk::ImageLayout],
    ops: &[(bool, bool)],
    depth: Option<(TextureFormat, vk::ImageLayout, bool, bool)>,
) -> Result<vk::RenderPass, String> {
    let mut attachments = Vec::with_capacity(colors.len() + 1);
    let mut color_refs = Vec::with_capacity(colors.len());
    for (idx, maybe_fmt) in colors.iter().enumerate() {
        if let Some(fmt) = maybe_fmt {
            let (load_clear, store) = ops[idx];
            let init = initials[idx];
            attachments.push(
                vk::AttachmentDescription::default()
                    .format(fmt.to_vk())
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .load_op(if load_clear {
                        vk::AttachmentLoadOp::CLEAR
                    } else if init == vk::ImageLayout::UNDEFINED {
                        vk::AttachmentLoadOp::DONT_CARE
                    } else {
                        vk::AttachmentLoadOp::LOAD
                    })
                    .store_op(if store {
                        vk::AttachmentStoreOp::STORE
                    } else {
                        vk::AttachmentStoreOp::DONT_CARE
                    })
                    .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
                    .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
                    .initial_layout(init)
                    .final_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL),
            );
            color_refs.push(vk::AttachmentReference {
                attachment: (attachments.len() - 1) as u32,
                layout: vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            });
        } else {
            color_refs.push(vk::AttachmentReference {
                attachment: vk::ATTACHMENT_UNUSED,
                layout: vk::ImageLayout::UNDEFINED,
            });
        }
    }
    let depth_ref = depth.map(|(fmt, init, load_clear, store)| {
        attachments.push(
            vk::AttachmentDescription::default()
                .format(fmt.to_vk())
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(if load_clear {
                    vk::AttachmentLoadOp::CLEAR
                } else if init == vk::ImageLayout::UNDEFINED {
                    vk::AttachmentLoadOp::DONT_CARE
                } else {
                    vk::AttachmentLoadOp::LOAD
                })
                .store_op(if store {
                    vk::AttachmentStoreOp::STORE
                } else {
                    vk::AttachmentStoreOp::DONT_CARE
                })
                .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
                .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
                .initial_layout(init)
                .final_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL),
        );
        vk::AttachmentReference {
            attachment: (attachments.len() - 1) as u32,
            layout: vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
        }
    });

    let mut subpass = vk::SubpassDescription::default()
        .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
        .color_attachments(&color_refs);
    if let Some(dref) = &depth_ref {
        subpass = subpass.depth_stencil_attachment(dref);
    }
    let subpasses = [subpass];
    let deps = [vk::SubpassDependency::default()
        .src_subpass(vk::SUBPASS_EXTERNAL)
        .dst_subpass(0)
        .src_stage_mask(
            vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS
                | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
        )
        .dst_stage_mask(
            vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS
                | vk::PipelineStageFlags::LATE_FRAGMENT_TESTS,
        )
        .src_access_mask(
            vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
        )
        .dst_access_mask(
            vk::AccessFlags::COLOR_ATTACHMENT_READ
                | vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_READ
                | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
        )];

    let info = vk::RenderPassCreateInfo::default()
        .attachments(&attachments)
        .subpasses(&subpasses)
        .dependencies(&deps);
    unsafe { raw.create_render_pass(&info, None) }.map_err(|e| format!("vkCreateRenderPass: {e:?}"))
}

#[derive(Clone)]
pub struct Device {
    pub(crate) inner: Arc<DeviceInner>,
}

impl Device {
    pub fn raw_hdr_metadata(&self) -> Option<&ash::ext::hdr_metadata::Device> {
        let _ = (
            &self.inner.instance,
            &self.inner.entry,
            &self.inner.swapchain_ext,
        );
        self.inner.hdr_metadata_ext.as_ref()
    }

    pub fn has_enabled_extension(&self, name: &CStr) -> bool {
        self.inner
            .enabled_extension_names
            .iter()
            .any(|e| e.as_c_str() == name)
    }

    pub fn is_device_lost(&self) -> bool {
        self.inner.device_lost.load(Ordering::Acquire)
    }

    pub fn features(&self) -> Features {
        self.inner.features
    }

    pub fn limits(&self) -> Limits {
        self.inner.limits.clone()
    }

    pub fn adapter_info(&self) -> AdapterInfo {
        self.inner.info.clone()
    }

    pub fn push_error_scope(&self, filter: ErrorFilter) -> ErrorScopeGuard {
        ErrorState::push(&self.inner.errors, filter)
    }

    pub fn on_uncaptured_error(&self, cb: Arc<dyn Fn(Error) + Send + Sync>) {
        ErrorState::set_uncaptured(&self.inner.errors, cb);
    }

    pub fn set_device_lost_callback(
        &self,
        cb: impl Fn(DeviceLostReason, String) + Send + Sync + 'static,
    ) {
        *self.inner.lost_cb.lock() = Some(Box::new(cb));
    }

    pub fn create_command_encoder(&self, desc: &CommandEncoderDescriptor<'_>) -> CommandEncoder {
        CommandEncoder::new(self.inner.clone(), desc)
    }

    pub fn create_shader_module<'a>(
        &self,
        desc: impl std::borrow::Borrow<ShaderModuleDescriptor<'a>>,
    ) -> ShaderModule {
        ShaderModule::from_descriptor(&self.inner, desc.borrow())
    }

    pub fn create_bind_group_layout(
        &self,
        desc: &BindGroupLayoutDescriptor<'_>,
    ) -> BindGroupLayout {
        let bindings: Vec<vk::DescriptorSetLayoutBinding<'_>> = desc
            .entries
            .iter()
            .map(|e| {
                let ty = match e.ty {
                    BindingType::Buffer { ty, .. } => match ty {
                        BufferBindingType::Uniform => vk::DescriptorType::UNIFORM_BUFFER,
                        BufferBindingType::Storage { .. } => vk::DescriptorType::STORAGE_BUFFER,
                    },
                    BindingType::Sampler(_) => vk::DescriptorType::SAMPLER,
                    BindingType::Texture { .. } => vk::DescriptorType::SAMPLED_IMAGE,
                    BindingType::StorageTexture { .. } => vk::DescriptorType::STORAGE_IMAGE,
                    BindingType::AccelerationStructure { .. } => {
                        vk::DescriptorType::ACCELERATION_STRUCTURE_KHR
                    }
                };
                vk::DescriptorSetLayoutBinding {
                    binding: e.binding,
                    descriptor_type: ty,
                    descriptor_count: e.count.map_or(1, |c| c.get()),
                    stage_flags: e.visibility.to_vk(),
                    p_immutable_samplers: std::ptr::null(),
                    _marker: std::marker::PhantomData,
                }
            })
            .collect();
        let info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings);
        let raw = unsafe { self.inner.raw.create_descriptor_set_layout(&info, None) }
            .unwrap_or_else(|e| {
                ErrorState::record(
                    &self.inner.errors,
                    Error::Validation {
                        source: format!("{e:?}"),
                        description: format!("vkCreateDescriptorSetLayout: {e:?}"),
                    },
                );
                vk::DescriptorSetLayout::null()
            });
        BindGroupLayout {
            inner: Arc::new(BindGroupLayoutInner {
                device: self.inner.clone(),
                raw,
                entries: desc.entries.to_vec(),
            }),
        }
    }

    pub fn create_bind_group(&self, desc: &BindGroupDescriptor<'_>) -> BindGroup {
        let (pool, set) = self
            .inner
            .allocate_descriptor_set(desc.layout.inner.raw)
            .unwrap_or((vk::DescriptorPool::null(), vk::DescriptorSet::null()));
        let mut keep_buffers = Vec::new();
        let mut sampled_views = Vec::new();
        let mut storage_views = Vec::new();
        let mut keep_samplers = Vec::new();
        let mut keep_tlas = Vec::new();

        if set != vk::DescriptorSet::null() {
            let mut buf_infos = Vec::new();
            let mut img_infos = Vec::new();
            let mut accel_handles = Vec::new();
            let mut accel_infos = Vec::new();
            let mut writes: Vec<(u32, vk::DescriptorType, u32, usize, usize)> = Vec::new();

            for entry in desc.entries {
                let layout_entry = desc
                    .layout
                    .inner
                    .entries
                    .iter()
                    .find(|l| l.binding == entry.binding);
                match &entry.resource {
                    BindingResource::Buffer(b) => {
                        keep_buffers.push(b.buffer.clone());
                        let dtype = match layout_entry.map(|l| l.ty) {
                            Some(BindingType::Buffer {
                                ty: BufferBindingType::Storage { .. },
                                ..
                            }) => vk::DescriptorType::STORAGE_BUFFER,
                            _ => vk::DescriptorType::UNIFORM_BUFFER,
                        };
                        let idx = buf_infos.len();
                        buf_infos.push(vk::DescriptorBufferInfo {
                            buffer: b.buffer.inner.raw,
                            offset: b.offset,
                            range: b.size.map_or(vk::WHOLE_SIZE, |s| s.get()),
                        });
                        writes.push((entry.binding, dtype, 1, idx, 0));
                    }
                    BindingResource::BufferArray(arr) => {
                        let start = buf_infos.len();
                        for b in *arr {
                            keep_buffers.push(b.buffer.clone());
                            buf_infos.push(vk::DescriptorBufferInfo {
                                buffer: b.buffer.inner.raw,
                                offset: b.offset,
                                range: b.size.map_or(vk::WHOLE_SIZE, |s| s.get()),
                            });
                        }
                        writes.push((
                            entry.binding,
                            vk::DescriptorType::STORAGE_BUFFER,
                            arr.len() as u32,
                            start,
                            0,
                        ));
                    }
                    BindingResource::Sampler(s) => {
                        keep_samplers.push((*s).clone());
                        let idx = img_infos.len();
                        img_infos.push(vk::DescriptorImageInfo {
                            sampler: s.inner.raw,
                            image_view: vk::ImageView::null(),
                            image_layout: vk::ImageLayout::UNDEFINED,
                        });
                        writes.push((entry.binding, vk::DescriptorType::SAMPLER, 1, idx, 0));
                    }
                    BindingResource::SamplerArray(arr) => {
                        let start = img_infos.len();
                        for s in *arr {
                            keep_samplers.push((*s).clone());
                            img_infos.push(vk::DescriptorImageInfo {
                                sampler: s.inner.raw,
                                image_view: vk::ImageView::null(),
                                image_layout: vk::ImageLayout::UNDEFINED,
                            });
                        }
                        writes.push((
                            entry.binding,
                            vk::DescriptorType::SAMPLER,
                            arr.len() as u32,
                            start,
                            0,
                        ));
                    }
                    BindingResource::TextureView(v) => {
                        let is_storage = matches!(
                            layout_entry.map(|l| l.ty),
                            Some(BindingType::StorageTexture { .. })
                        );
                        let (dtype, layout) = if is_storage {
                            storage_views.push((*v).clone());
                            (vk::DescriptorType::STORAGE_IMAGE, vk::ImageLayout::GENERAL)
                        } else {
                            sampled_views.push((*v).clone());
                            (
                                vk::DescriptorType::SAMPLED_IMAGE,
                                vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                            )
                        };
                        let idx = img_infos.len();
                        img_infos.push(vk::DescriptorImageInfo {
                            sampler: vk::Sampler::null(),
                            image_view: v.inner.raw,
                            image_layout: layout,
                        });
                        writes.push((entry.binding, dtype, 1, idx, 0));
                    }
                    BindingResource::TextureViewArray(arr) => {
                        let start = img_infos.len();
                        for v in *arr {
                            sampled_views.push((*v).clone());
                            img_infos.push(vk::DescriptorImageInfo {
                                sampler: vk::Sampler::null(),
                                image_view: v.inner.raw,
                                image_layout: vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL,
                            });
                        }
                        writes.push((
                            entry.binding,
                            vk::DescriptorType::SAMPLED_IMAGE,
                            arr.len() as u32,
                            start,
                            0,
                        ));
                    }
                    BindingResource::AccelerationStructure(tlas) => {
                        keep_tlas.push((*tlas).clone());
                        let h_idx = accel_handles.len();
                        accel_handles.push(tlas.inner.raw);
                        let i_idx = accel_infos.len();
                        accel_infos.push(vk::WriteDescriptorSetAccelerationStructureKHR::default());
                        writes.push((
                            entry.binding,
                            vk::DescriptorType::ACCELERATION_STRUCTURE_KHR,
                            1,
                            h_idx,
                            i_idx,
                        ));
                    }
                }
            }

            for (i, w) in accel_infos.iter_mut().enumerate() {
                w.acceleration_structure_count = 1;
                w.p_acceleration_structures = &accel_handles[i];
            }

            let vk_writes: Vec<vk::WriteDescriptorSet<'_>> = writes
                .iter()
                .filter_map(|&(binding, dtype, count, start, a_idx)| {
                    if count == 0 {
                        return None;
                    }
                    let mut w = vk::WriteDescriptorSet::default()
                        .dst_set(set)
                        .dst_binding(binding)
                        .descriptor_type(dtype);
                    match dtype {
                        vk::DescriptorType::UNIFORM_BUFFER | vk::DescriptorType::STORAGE_BUFFER => {
                            w = w.buffer_info(&buf_infos[start..start + count as usize]);
                        }
                        vk::DescriptorType::SAMPLED_IMAGE
                        | vk::DescriptorType::SAMPLER
                        | vk::DescriptorType::STORAGE_IMAGE => {
                            w = w.image_info(&img_infos[start..start + count as usize]);
                        }
                        vk::DescriptorType::ACCELERATION_STRUCTURE_KHR => {
                            w.descriptor_count = 1;
                            w.p_next = (&accel_infos[a_idx]
                                as *const vk::WriteDescriptorSetAccelerationStructureKHR)
                                .cast();
                        }
                        _ => {}
                    }
                    Some(w)
                })
                .collect();
            if !vk_writes.is_empty() {
                unsafe { self.inner.raw.update_descriptor_sets(&vk_writes, &[]) };
            }
        }

        BindGroup {
            inner: Arc::new(BindGroupInner {
                device: self.inner.clone(),
                raw: set,
                pool,
                _keep_buffers: keep_buffers,
                sampled_views,
                storage_views,
                _keep_samplers: keep_samplers,
                _keep_tlas: keep_tlas,
            }),
        }
    }

    pub fn create_pipeline_layout(&self, desc: &PipelineLayoutDescriptor<'_>) -> PipelineLayout {
        let max_sets = self.inner.limits.max_bind_groups;
        let set_remap = compute_set_remap(desc, max_sets);
        let layouts: Vec<vk::DescriptorSetLayout> =
            if desc.bind_group_layouts.len() <= max_sets as usize {
                desc.bind_group_layouts
                    .iter()
                    .map(|l| l.map_or(self.inner.empty_set_layout, |g| g.inner.raw))
                    .collect()
            } else {
                desc.bind_group_layouts
                    .iter()
                    .filter_map(|l| l.map(|g| g.inner.raw))
                    .collect()
            };
        let push_ranges = if desc.immediate_size > 0 {
            vec![vk::PushConstantRange {
                stage_flags: vk::ShaderStageFlags::ALL,
                offset: 0,
                size: desc.immediate_size,
            }]
        } else {
            Vec::new()
        };
        let mut info = vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts);
        if !push_ranges.is_empty() {
            info = info.push_constant_ranges(&push_ranges);
        }
        let raw =
            unsafe { self.inner.raw.create_pipeline_layout(&info, None) }.unwrap_or_else(|e| {
                ErrorState::record(
                    &self.inner.errors,
                    Error::Validation {
                        source: format!("{e:?}"),
                        description: format!("vkCreatePipelineLayout: {e:?}"),
                    },
                );
                vk::PipelineLayout::null()
            });
        PipelineLayout {
            inner: Arc::new(PipelineLayoutInner {
                device: self.inner.clone(),
                raw,
                set_remap,
                bind_group_layouts: desc.bind_group_layouts.iter().map(|l| l.cloned()).collect(),
            }),
        }
    }

    pub fn create_render_pipeline(&self, desc: &RenderPipelineDescriptor<'_>) -> RenderPipeline {
        create_render_pipeline(&self.inner, desc)
    }

    pub fn create_compute_pipeline(&self, desc: &ComputePipelineDescriptor<'_>) -> ComputePipeline {
        create_compute_pipeline(&self.inner, desc)
    }

    pub fn create_buffer(&self, desc: &BufferDescriptor<'_>) -> Buffer {
        if desc.usage.contains(BufferUsages::MAP_READ)
            && desc.usage.contains(BufferUsages::MAP_WRITE)
        {
            ErrorState::record(
                &self.inner.errors,
                Error::Validation {
                    source: "Invalid buffer usage".into(),
                    description: "BufferUsages cannot include both MAP_READ and MAP_WRITE".into(),
                },
            );
        }
        let over_limit = desc.size > self.inner.limits.max_buffer_size;
        if over_limit {
            ErrorState::record(
                &self.inner.errors,
                Error::Validation {
                    source: "Buffer size exceeds device limit".into(),
                    description: format!(
                        "Requested buffer size {} exceeds max_buffer_size {}",
                        desc.size, self.inner.limits.max_buffer_size
                    ),
                },
            );
        }
        let mut vk_usage = vk::BufferUsageFlags::empty();
        if desc.usage.contains(BufferUsages::COPY_SRC) {
            vk_usage |= vk::BufferUsageFlags::TRANSFER_SRC;
        }
        if desc.usage.contains(BufferUsages::COPY_DST) {
            vk_usage |= vk::BufferUsageFlags::TRANSFER_DST;
        }
        if desc.usage.contains(BufferUsages::INDEX) {
            vk_usage |= vk::BufferUsageFlags::INDEX_BUFFER;
        }
        if desc.usage.contains(BufferUsages::VERTEX) {
            vk_usage |= vk::BufferUsageFlags::VERTEX_BUFFER;
        }
        if desc.usage.contains(BufferUsages::UNIFORM) {
            vk_usage |= vk::BufferUsageFlags::UNIFORM_BUFFER;
        }
        if desc.usage.contains(BufferUsages::STORAGE) {
            vk_usage |= vk::BufferUsageFlags::STORAGE_BUFFER;
        }
        if desc.usage.contains(BufferUsages::INDIRECT) {
            vk_usage |= vk::BufferUsageFlags::INDIRECT_BUFFER;
        }
        if desc.usage.contains(BufferUsages::BLAS_INPUT)
            || desc.usage.contains(BufferUsages::TLAS_INPUT)
        {
            vk_usage |= vk::BufferUsageFlags::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR
                | vk::BufferUsageFlags::STORAGE_BUFFER;
        }
        if self.inner.accel.is_some()
            && !vk_usage.is_empty()
            && desc.usage.intersects(
                BufferUsages::VERTEX
                    | BufferUsages::INDEX
                    | BufferUsages::STORAGE
                    | BufferUsages::BLAS_INPUT
                    | BufferUsages::TLAS_INPUT,
            )
        {
            vk_usage |= vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS;
        }
        if vk_usage.is_empty() {
            vk_usage = vk::BufferUsageFlags::TRANSFER_DST;
        }

        let size = desc.size.max(4);
        let info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(vk_usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        let raw = if over_limit {
            vk::Buffer::null()
        } else {
            unsafe { self.inner.raw.create_buffer(&info, None) }.unwrap_or_else(|e| {
                ErrorState::record(
                    &self.inner.errors,
                    Error::OutOfMemory {
                        source: format!("vkCreateBuffer: {e:?}"),
                    },
                );
                vk::Buffer::null()
            })
        };
        let reqs = if raw != vk::Buffer::null() {
            unsafe { self.inner.raw.get_buffer_memory_requirements(raw) }
        } else {
            vk::MemoryRequirements::default()
        };
        let location = if desc.usage.contains(BufferUsages::MAP_READ) {
            MemoryLocation::GpuToCpu
        } else if desc.usage.contains(BufferUsages::MAP_WRITE) || desc.mapped_at_creation {
            MemoryLocation::CpuToGpu
        } else {
            MemoryLocation::GpuOnly
        };
        let allocation = if raw != vk::Buffer::null() {
            self.inner.allocator.lock().as_mut().and_then(|alloc| {
                alloc
                    .allocate(&AllocationCreateDesc {
                        name: desc.label.unwrap_or("buffer"),
                        requirements: reqs,
                        location,
                        linear: true,
                        allocation_scheme: AllocationScheme::GpuAllocatorManaged,
                    })
                    .ok()
            })
        } else {
            None
        };
        let mapped_ptr = allocation
            .as_ref()
            .and_then(|a| a.mapped_ptr().map(|p| p.as_ptr().cast::<u8>()));
        if let Some(alloc) = allocation.as_ref()
            && raw != vk::Buffer::null()
        {
            let _ = unsafe {
                self.inner
                    .raw
                    .bind_buffer_memory(raw, alloc.memory(), alloc.offset())
            };
        }
        let device_address = if vk_usage.contains(vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS)
            && raw != vk::Buffer::null()
        {
            unsafe {
                self.inner
                    .raw
                    .get_buffer_device_address(&vk::BufferDeviceAddressInfo::default().buffer(raw))
            }
        } else {
            0
        };
        Buffer {
            inner: Arc::new(BufferInner {
                device: self.inner.clone(),
                raw,
                allocation: Mutex::new(allocation),
                size: desc.size,
                usage: desc.usage,
                host_visible: mapped_ptr.is_some(),
                mapped_ptr,
                device_address,
                label: desc.label.map(str::to_owned),
            }),
        }
    }

    pub fn create_texture(&self, desc: &TextureDescriptor<'_>) -> Texture {
        let mut vk_usage = vk::ImageUsageFlags::empty();
        if desc.usage.contains(TextureUsages::COPY_SRC) {
            vk_usage |= vk::ImageUsageFlags::TRANSFER_SRC;
        }
        if desc.usage.contains(TextureUsages::COPY_DST) {
            vk_usage |= vk::ImageUsageFlags::TRANSFER_DST;
        }
        if desc.usage.contains(TextureUsages::TEXTURE_BINDING) {
            vk_usage |= vk::ImageUsageFlags::SAMPLED;
        }
        if desc
            .usage
            .intersects(TextureUsages::STORAGE_BINDING | TextureUsages::STORAGE_ATOMIC)
        {
            vk_usage |= vk::ImageUsageFlags::STORAGE;
        }
        if desc.usage.contains(TextureUsages::RENDER_ATTACHMENT) {
            if desc.format.is_depth_stencil_format() {
                vk_usage |= vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT;
            } else {
                vk_usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
            }
        }
        if vk_usage.is_empty() {
            vk_usage = vk::ImageUsageFlags::SAMPLED;
        }
        let (image_type, extent, array_layers) = match desc.dimension {
            TextureDimension::D1 => (
                vk::ImageType::TYPE_1D,
                vk::Extent3D {
                    width: desc.size.width.max(1),
                    height: 1,
                    depth: 1,
                },
                desc.size.depth_or_array_layers.max(1),
            ),
            TextureDimension::D2 => (
                vk::ImageType::TYPE_2D,
                vk::Extent3D {
                    width: desc.size.width.max(1),
                    height: desc.size.height.max(1),
                    depth: 1,
                },
                desc.size.depth_or_array_layers.max(1),
            ),
            TextureDimension::D3 => (
                vk::ImageType::TYPE_3D,
                vk::Extent3D {
                    width: desc.size.width.max(1),
                    height: desc.size.height.max(1),
                    depth: desc.size.depth_or_array_layers.max(1),
                },
                1,
            ),
        };
        let mut flags = vk::ImageCreateFlags::empty();
        if desc.dimension == TextureDimension::D2
            && array_layers >= 6
            && desc.size.width == desc.size.height
        {
            flags |= vk::ImageCreateFlags::CUBE_COMPATIBLE;
        }
        if !desc.view_formats.is_empty() {
            flags |= vk::ImageCreateFlags::MUTABLE_FORMAT;
        }
        let samples = match desc.sample_count {
            2 => vk::SampleCountFlags::TYPE_2,
            4 => vk::SampleCountFlags::TYPE_4,
            8 => vk::SampleCountFlags::TYPE_8,
            _ => vk::SampleCountFlags::TYPE_1,
        };
        let info = vk::ImageCreateInfo::default()
            .flags(flags)
            .image_type(image_type)
            .format(desc.format.to_vk())
            .extent(extent)
            .mip_levels(desc.mip_level_count.max(1))
            .array_layers(array_layers)
            .samples(samples)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk_usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let raw = unsafe { self.inner.raw.create_image(&info, None) }.unwrap_or_else(|e| {
            ErrorState::record(
                &self.inner.errors,
                Error::OutOfMemory {
                    source: format!("vkCreateImage: {e:?}"),
                },
            );
            vk::Image::null()
        });
        let allocation = if raw != vk::Image::null() {
            let reqs = unsafe { self.inner.raw.get_image_memory_requirements(raw) };
            let alloc = self.inner.allocator.lock().as_mut().and_then(|allocator| {
                allocator
                    .allocate(&AllocationCreateDesc {
                        name: desc.label.unwrap_or("texture"),
                        requirements: reqs,
                        location: MemoryLocation::GpuOnly,
                        linear: false,
                        allocation_scheme: AllocationScheme::GpuAllocatorManaged,
                    })
                    .ok()
            });
            if let Some(a) = alloc.as_ref() {
                let _ = unsafe {
                    self.inner
                        .raw
                        .bind_image_memory(raw, a.memory(), a.offset())
                };
            }
            alloc
        } else {
            None
        };
        Texture {
            inner: Arc::new(TextureInner {
                device: self.inner.clone(),
                raw,
                allocation: Mutex::new(allocation),
                size: desc.size,
                mip_level_count: desc.mip_level_count.max(1),
                sample_count: desc.sample_count.max(1),
                dimension: desc.dimension,
                format: desc.format,
                usage: desc.usage,
                layout: Mutex::new(vk::ImageLayout::UNDEFINED),
                owns_image: true,
                label: desc.label.map(str::to_owned),
            }),
        }
    }

    pub fn create_sampler(&self, desc: &SamplerDescriptor<'_>) -> Sampler {
        let info = vk::SamplerCreateInfo::default()
            .mag_filter(desc.mag_filter.to_vk())
            .min_filter(desc.min_filter.to_vk())
            .mipmap_mode(desc.mipmap_filter.to_vk())
            .address_mode_u(desc.address_mode_u.to_vk())
            .address_mode_v(desc.address_mode_v.to_vk())
            .address_mode_w(desc.address_mode_w.to_vk())
            .min_lod(desc.lod_min_clamp)
            .max_lod(desc.lod_max_clamp)
            .anisotropy_enable(desc.anisotropy_clamp > 1)
            .max_anisotropy(f32::from(desc.anisotropy_clamp))
            .compare_enable(desc.compare.is_some())
            .compare_op(desc.compare.map_or(vk::CompareOp::ALWAYS, |c| c.to_vk()))
            .border_color(match desc.border_color {
                Some(SamplerBorderColor::OpaqueBlack) => vk::BorderColor::FLOAT_OPAQUE_BLACK,
                Some(SamplerBorderColor::OpaqueWhite) => vk::BorderColor::FLOAT_OPAQUE_WHITE,
                _ => vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
            });
        let raw =
            unsafe { self.inner.raw.create_sampler(&info, None) }.unwrap_or(vk::Sampler::null());
        Sampler {
            inner: Arc::new(SamplerInner {
                device: self.inner.clone(),
                raw,
            }),
        }
    }

    pub fn create_query_set(&self, desc: &QuerySetDescriptor<'_>) -> QuerySet {
        let (query_type, stats, stat_count) = match desc.ty {
            QueryType::Timestamp => (
                vk::QueryType::TIMESTAMP,
                vk::QueryPipelineStatisticFlags::empty(),
                0,
            ),
            QueryType::Occlusion => (
                vk::QueryType::OCCLUSION,
                vk::QueryPipelineStatisticFlags::empty(),
                0,
            ),
            QueryType::PipelineStatistics(flags) => {
                let mut vk_flags = vk::QueryPipelineStatisticFlags::empty();
                let mut n = 0u32;
                if flags.contains(crate::types::PipelineStatisticsTypes::VERTEX_SHADER_INVOCATIONS)
                {
                    vk_flags |= vk::QueryPipelineStatisticFlags::VERTEX_SHADER_INVOCATIONS;
                    n += 1;
                }
                if flags.contains(crate::types::PipelineStatisticsTypes::CLIPPER_INVOCATIONS) {
                    vk_flags |= vk::QueryPipelineStatisticFlags::CLIPPING_INVOCATIONS;
                    n += 1;
                }
                if flags.contains(crate::types::PipelineStatisticsTypes::CLIPPER_PRIMITIVES_OUT) {
                    vk_flags |= vk::QueryPipelineStatisticFlags::CLIPPING_PRIMITIVES;
                    n += 1;
                }
                if flags
                    .contains(crate::types::PipelineStatisticsTypes::FRAGMENT_SHADER_INVOCATIONS)
                {
                    vk_flags |= vk::QueryPipelineStatisticFlags::FRAGMENT_SHADER_INVOCATIONS;
                    n += 1;
                }
                if flags.contains(crate::types::PipelineStatisticsTypes::COMPUTE_SHADER_INVOCATIONS)
                {
                    vk_flags |= vk::QueryPipelineStatisticFlags::COMPUTE_SHADER_INVOCATIONS;
                    n += 1;
                }
                (vk::QueryType::PIPELINE_STATISTICS, vk_flags, n.max(1))
            }
        };
        let info = vk::QueryPoolCreateInfo::default()
            .query_type(query_type)
            .query_count(desc.count.max(1))
            .pipeline_statistics(stats);
        let raw = unsafe { self.inner.raw.create_query_pool(&info, None) }
            .unwrap_or(vk::QueryPool::null());
        QuerySet {
            inner: Arc::new(QuerySetInner {
                device: self.inner.clone(),
                raw,
                ty: desc.ty,
                stat_count,
            }),
        }
    }

    pub fn create_blas(
        &self,
        desc: &CreateBlasDescriptor<'_>,
        sizes: BlasGeometrySizeDescriptors,
    ) -> Blas {
        let BlasGeometrySizeDescriptors::Triangles { descriptors } = sizes;
        let Some(accel) = self.inner.accel.as_ref() else {
            let dummy_buf = self.create_buffer(&BufferDescriptor {
                label: desc.label,
                size: 256,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            return Blas {
                inner: Arc::new(BlasInner {
                    device: self.inner.clone(),
                    raw: vk::AccelerationStructureKHR::null(),
                    _buffer: dummy_buf,
                    device_address: 0,
                }),
            };
        };
        let mut vk_geoms = Vec::with_capacity(descriptors.len());
        let mut counts = Vec::with_capacity(descriptors.len());
        for d in &descriptors {
            let tri = vk::AccelerationStructureGeometryTrianglesDataKHR::default()
                .vertex_format(d.vertex_format.to_vk())
                .max_vertex(d.vertex_count.saturating_sub(1));
            let mut flags = vk::GeometryFlagsKHR::empty();
            if d.flags.contains(AccelerationStructureGeometryFlags::OPAQUE) {
                flags |= vk::GeometryFlagsKHR::OPAQUE;
            }
            vk_geoms.push(
                vk::AccelerationStructureGeometryKHR::default()
                    .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
                    .flags(flags)
                    .geometry(vk::AccelerationStructureGeometryDataKHR { triangles: tri }),
            );
            counts.push(d.index_count.unwrap_or(d.vertex_count) / 3);
        }
        let build_info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
            .ty(vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL)
            .geometries(&vk_geoms);
        let mut size_info = vk::AccelerationStructureBuildSizesInfoKHR::default();
        unsafe {
            accel.get_acceleration_structure_build_sizes(
                vk::AccelerationStructureBuildTypeKHR::DEVICE,
                &build_info,
                &counts,
                &mut size_info,
            );
        }
        let storage_buf = self.create_buffer(&BufferDescriptor {
            label: desc.label,
            size: size_info.acceleration_structure_size.max(256),
            usage: BufferUsages::STORAGE | BufferUsages::BLAS_INPUT,
            mapped_at_creation: false,
        });
        let create_info = vk::AccelerationStructureCreateInfoKHR::default()
            .buffer(storage_buf.inner.raw)
            .size(size_info.acceleration_structure_size.max(256))
            .ty(vk::AccelerationStructureTypeKHR::BOTTOM_LEVEL);
        let raw = unsafe { accel.create_acceleration_structure(&create_info, None) }
            .unwrap_or(vk::AccelerationStructureKHR::null());
        let addr = if raw != vk::AccelerationStructureKHR::null() {
            unsafe {
                accel.get_acceleration_structure_device_address(
                    &vk::AccelerationStructureDeviceAddressInfoKHR::default()
                        .acceleration_structure(raw),
                )
            }
        } else {
            0
        };
        Blas {
            inner: Arc::new(BlasInner {
                device: self.inner.clone(),
                raw,
                _buffer: storage_buf,
                device_address: addr,
            }),
        }
    }

    pub fn create_tlas(&self, desc: &CreateTlasDescriptor<'_>) -> Tlas {
        let max_instances = desc.max_instances.max(1);
        let instances_buffer = self.create_buffer(&BufferDescriptor {
            label: Some("TLAS instances"),
            size: u64::from(max_instances)
                * std::mem::size_of::<vk::AccelerationStructureInstanceKHR>() as u64,
            usage: BufferUsages::TLAS_INPUT | BufferUsages::MAP_WRITE,
            mapped_at_creation: true,
        });
        let Some(accel) = self.inner.accel.as_ref() else {
            let dummy = self.create_buffer(&BufferDescriptor {
                label: desc.label,
                size: 256,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            return Tlas::new(
                Arc::new(TlasInner {
                    device: self.inner.clone(),
                    raw: vk::AccelerationStructureKHR::null(),
                    _buffer: dummy,
                    instances_buffer,
                    slots: Mutex::new(vec![None; desc.max_instances as usize]),
                }),
                desc.max_instances,
            );
        };
        let inst_data =
            vk::AccelerationStructureGeometryInstancesDataKHR::default().array_of_pointers(false);
        let geom = vk::AccelerationStructureGeometryKHR::default()
            .geometry_type(vk::GeometryTypeKHR::INSTANCES)
            .geometry(vk::AccelerationStructureGeometryDataKHR {
                instances: inst_data,
            });
        let geoms = [geom];
        let build_info = vk::AccelerationStructureBuildGeometryInfoKHR::default()
            .ty(vk::AccelerationStructureTypeKHR::TOP_LEVEL)
            .geometries(&geoms);
        let mut size_info = vk::AccelerationStructureBuildSizesInfoKHR::default();
        unsafe {
            accel.get_acceleration_structure_build_sizes(
                vk::AccelerationStructureBuildTypeKHR::DEVICE,
                &build_info,
                &[max_instances],
                &mut size_info,
            );
        }
        let storage_buf = self.create_buffer(&BufferDescriptor {
            label: desc.label,
            size: size_info.acceleration_structure_size.max(256),
            usage: BufferUsages::STORAGE | BufferUsages::TLAS_INPUT,
            mapped_at_creation: false,
        });
        let create_info = vk::AccelerationStructureCreateInfoKHR::default()
            .buffer(storage_buf.inner.raw)
            .size(size_info.acceleration_structure_size.max(256))
            .ty(vk::AccelerationStructureTypeKHR::TOP_LEVEL);
        let raw = unsafe { accel.create_acceleration_structure(&create_info, None) }
            .unwrap_or(vk::AccelerationStructureKHR::null());
        Tlas::new(
            Arc::new(TlasInner {
                device: self.inner.clone(),
                raw,
                _buffer: storage_buf,
                instances_buffer,
                slots: Mutex::new(vec![None; desc.max_instances as usize]),
            }),
            desc.max_instances,
        )
    }

    pub fn poll(&self, poll_type: PollType) -> Result<bool, String> {
        match poll_type {
            PollType::Poll => {
                self.inner.flush_completed_fences();
                Ok(true)
            }
            PollType::Wait {
                submission_index,
                timeout,
            } => {
                let fences: Vec<vk::Fence> = {
                    let list = self.inner.in_flight.lock();
                    list.iter()
                        .filter(|f| submission_index.is_none_or(|target| f.index <= target))
                        .map(|f| f.fence)
                        .collect()
                };
                if !fences.is_empty() {
                    let ns =
                        timeout.map_or(u64::MAX, |d| d.as_nanos().min(u64::MAX as u128) as u64);
                    let res = unsafe { self.inner.raw.wait_for_fences(&fences, true, ns) };
                    if let Err(vk::Result::TIMEOUT) = res {
                        self.inner.flush_completed_fences();
                        return Err("timed out waiting for GPU".into());
                    }
                    if let Err(vk::Result::ERROR_DEVICE_LOST) = res {
                        self.inner.device_lost.store(true, Ordering::Release);
                        if let Some(cb) = self.inner.lost_cb.lock().as_ref() {
                            cb(DeviceLostReason::Unknown, "VK_ERROR_DEVICE_LOST".into());
                        }
                        return Err("device lost".into());
                    }
                }
                self.inner.flush_completed_fences();
                Ok(true)
            }
        }
    }

    pub fn generate_allocator_report(&self) -> Option<AllocatorReport> {
        self.inner.allocator.lock().as_ref().map(|a| {
            let report = a.generate_report();
            AllocatorReport {
                allocations: report
                    .allocations
                    .into_iter()
                    .map(|alloc| AllocationReport {
                        name: alloc.name,
                        size: alloc.size,
                    })
                    .collect(),
                total_allocated_bytes: report.total_allocated_bytes,
                total_reserved_bytes: report.total_capacity_bytes,
            }
        })
    }
}

pub struct AllocationReport {
    pub name: String,
    pub size: u64,
}

pub struct AllocatorReport {
    pub allocations: Vec<AllocationReport>,
    pub total_allocated_bytes: u64,
    pub total_reserved_bytes: u64,
}

#[derive(Clone)]
pub struct Queue {
    pub(crate) inner: Arc<DeviceInner>,
}

impl Queue {
    pub fn get_timestamp_period(&self) -> f32 {
        self.inner.props.limits.timestamp_period
    }

    pub fn write_buffer(&self, buffer: &Buffer, offset: u64, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        if let Some(ptr) = buffer.inner.mapped_ptr {
            // SAFETY: destination is mapped host-visible memory within buffer allocation bounds.
            unsafe {
                std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.add(offset as usize), data.len());
            }
            buffer.unmap();
            return;
        }
        let dev = Device {
            inner: self.inner.clone(),
        };
        let staging = dev.create_buffer(&BufferDescriptor {
            label: Some("write_buffer staging"),
            size: data.len() as u64,
            usage: BufferUsages::COPY_SRC | BufferUsages::MAP_WRITE,
            mapped_at_creation: true,
        });
        if let Some(ptr) = staging.inner.mapped_ptr {
            unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len()) };
            staging.unmap();
        }
        self.inner.submit_one_shot(|cmd| {
            let region = vk::BufferCopy {
                src_offset: 0,
                dst_offset: offset,
                size: data.len() as u64,
            };
            unsafe {
                self.inner
                    .raw
                    .cmd_copy_buffer(cmd, staging.inner.raw, buffer.inner.raw, &[region]);
            }
        });
    }

    pub fn write_texture(
        &self,
        texture: TexelCopyTextureInfo<'_>,
        data: &[u8],
        data_layout: TexelCopyBufferLayout,
        size: Extent3d,
    ) {
        if data.is_empty() || size.width == 0 || size.height == 0 || size.depth_or_array_layers == 0
        {
            return;
        }
        let dev = Device {
            inner: self.inner.clone(),
        };
        let slice_data = &data[data_layout.offset as usize..];
        let staging = dev.create_buffer(&BufferDescriptor {
            label: Some("write_texture staging"),
            size: slice_data.len() as u64,
            usage: BufferUsages::COPY_SRC | BufferUsages::MAP_WRITE,
            mapped_at_creation: true,
        });
        if let Some(ptr) = staging.inner.mapped_ptr {
            unsafe { std::ptr::copy_nonoverlapping(slice_data.as_ptr(), ptr, slice_data.len()) };
            staging.unmap();
        }
        let mut enc = dev.create_command_encoder(&CommandEncoderDescriptor { label: None });
        enc.copy_buffer_to_texture(
            TexelCopyBufferInfo {
                buffer: &staging,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: data_layout.bytes_per_row,
                    rows_per_image: data_layout.rows_per_image,
                },
            },
            texture,
            size,
        );
        let cb = enc.finish();
        self.submit([cb]);
    }

    pub fn submit<I: IntoIterator<Item = CommandBuffer>>(
        &self,
        command_buffers: I,
    ) -> SubmissionIndex {
        let buffers: Vec<CommandBuffer> = command_buffers.into_iter().collect();
        let raw_cmds: Vec<vk::CommandBuffer> = buffers
            .iter()
            .filter(|b| b.raw != vk::CommandBuffer::null())
            .map(|b| b.raw)
            .collect();
        let fence = unsafe {
            self.inner
                .raw
                .create_fence(&vk::FenceCreateInfo::default(), None)
        }
        .unwrap_or(vk::Fence::null());

        let submit = vk::SubmitInfo::default().command_buffers(&raw_cmds);
        {
            let q = self.inner.queue.lock();
            if unsafe { self.inner.raw.queue_submit(*q, &[submit], fence) }
                == Err(vk::Result::ERROR_DEVICE_LOST)
            {
                self.inner.device_lost.store(true, Ordering::Release);
            }
        }

        let index = self.inner.next_submission.fetch_add(1, Ordering::Relaxed);
        let map_callbacks: Vec<_> = self.inner.pending_maps.lock().drain(..).collect();
        let work_callbacks: Vec<_> = self.inner.work_done_cbs.lock().drain(..).collect();
        self.inner.in_flight.lock().push(InFlight {
            index,
            fence,
            _buffers: buffers,
            map_callbacks,
            work_callbacks,
        });
        self.inner.flush_completed_fences();
        index
    }

    pub fn present(&self, surface_tex: SurfaceTexture) {
        surface_tex.present();
    }

    pub fn on_submitted_work_done(&self, callback: impl FnOnce() + Send + 'static) {
        let mut inflight = self.inner.in_flight.lock();
        if let Some(last) = inflight.last_mut() {
            last.work_callbacks.push(Box::new(callback));
        } else {
            drop(inflight);
            callback();
        }
    }

    pub fn compact_blas(&self, blas: &Blas) -> Blas {
        blas.clone()
    }
}

pub(crate) struct SwapchainState {
    pub raw: vk::SwapchainKHR,
    pub images: Vec<Texture>,
}

pub struct Surface<'window> {
    pub(crate) _instance: Arc<InstanceInner>,
    pub(crate) surface_ext: ash::khr::surface::Instance,
    pub(crate) raw: vk::SurfaceKHR,
    pub(crate) swapchain: Mutex<Option<SwapchainState>>,
    pub(crate) _marker: std::marker::PhantomData<&'window ()>,
}

unsafe impl Send for Surface<'_> {}
unsafe impl Sync for Surface<'_> {}

impl Drop for Surface<'_> {
    fn drop(&mut self) {
        if let Some(state) = self.swapchain.get_mut().take()
            && let Some(image) = state.images.first()
        {
            let dev = &image.inner.device;
            unsafe {
                let _ = dev.raw.device_wait_idle();
                if let Some(ext) = dev.swapchain_ext.as_ref() {
                    ext.destroy_swapchain(state.raw, None);
                }
            }
        }
        unsafe { self.surface_ext.destroy_surface(self.raw, None) };
    }
}

impl Surface<'_> {
    pub(crate) fn supports_adapter(&self, adapter: &Adapter) -> bool {
        unsafe {
            self.surface_ext.get_physical_device_surface_support(
                adapter.physical_device,
                adapter.queue_family,
                self.raw,
            )
        }
        .unwrap_or(false)
    }

    pub fn get_capabilities(&self, adapter: &Adapter) -> SurfaceCapabilities {
        let phd = adapter.physical_device;
        let formats_vk = unsafe {
            self.surface_ext
                .get_physical_device_surface_formats(phd, self.raw)
        }
        .unwrap_or_default();
        let present_vk = unsafe {
            self.surface_ext
                .get_physical_device_surface_present_modes(phd, self.raw)
        }
        .unwrap_or_default();
        let surf_caps = unsafe {
            self.surface_ext
                .get_physical_device_surface_capabilities(phd, self.raw)
        }
        .unwrap_or_default();

        let mut formats = Vec::new();
        let mut format_capabilities = Vec::new();
        for sf in formats_vk {
            if let Some(fmt) = TextureFormat::from_vk(sf.format) {
                if !formats.contains(&fmt) {
                    formats.push(fmt);
                }
                let cs = match sf.color_space {
                    vk::ColorSpaceKHR::HDR10_ST2084_EXT => SurfaceColorSpaces::BT2100_PQ,
                    vk::ColorSpaceKHR::HDR10_HLG_EXT => SurfaceColorSpaces::BT2100_HLG,
                    vk::ColorSpaceKHR::EXTENDED_SRGB_LINEAR_EXT => {
                        SurfaceColorSpaces::EXTENDED_SRGB_LINEAR
                    }
                    _ => SurfaceColorSpaces::SRGB,
                };
                if let Some(existing) = format_capabilities
                    .iter_mut()
                    .find(|c: &&mut SurfaceFormatCapabilities| c.format == fmt)
                {
                    existing.color_spaces |= cs;
                } else {
                    format_capabilities.push(SurfaceFormatCapabilities {
                        format: fmt,
                        color_spaces: cs,
                    });
                }
            }
        }
        let mut present_modes: Vec<PresentMode> = present_vk
            .into_iter()
            .filter_map(|p| match p {
                vk::PresentModeKHR::FIFO => Some(PresentMode::Fifo),
                vk::PresentModeKHR::FIFO_RELAXED => Some(PresentMode::FifoRelaxed),
                vk::PresentModeKHR::MAILBOX => Some(PresentMode::Mailbox),
                vk::PresentModeKHR::IMMEDIATE => Some(PresentMode::Immediate),
                _ => None,
            })
            .collect();
        if !present_modes.contains(&PresentMode::Fifo) {
            present_modes.push(PresentMode::Fifo);
        }
        let mut usages = TextureUsages::RENDER_ATTACHMENT;
        if surf_caps
            .supported_usage_flags
            .contains(vk::ImageUsageFlags::TRANSFER_SRC)
        {
            usages |= TextureUsages::COPY_SRC;
        }
        if surf_caps
            .supported_usage_flags
            .contains(vk::ImageUsageFlags::TRANSFER_DST)
        {
            usages |= TextureUsages::COPY_DST;
        }
        SurfaceCapabilities {
            formats,
            present_modes,
            alpha_modes: vec![CompositeAlphaMode::Opaque],
            usages,
            format_capabilities,
        }
    }

    pub fn get_default_config(
        &self,
        adapter: &Adapter,
        width: u32,
        height: u32,
    ) -> Option<SurfaceConfiguration> {
        let caps = self.get_capabilities(adapter);
        let format = *caps.formats.first()?;
        Some(SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: *caps.present_modes.first().unwrap_or(&PresentMode::Fifo),
            desired_maximum_frame_latency: 2,
            alpha_mode: CompositeAlphaMode::Opaque,
            view_formats: Vec::new(),
            color_space: SurfaceColorSpace::Srgb,
        })
    }

    pub fn display_hdr_info(&self, _adapter: &Adapter) -> crate::types::DisplayHdrInfo {
        crate::types::DisplayHdrInfo::default()
    }

    pub fn configure(&self, device: &Device, config: &SurfaceConfiguration) {
        let Some(swap_ext) = device.inner.swapchain_ext.as_ref() else {
            return;
        };
        let phd = device.inner.physical_device;
        let surf_caps = unsafe {
            self.surface_ext
                .get_physical_device_surface_capabilities(phd, self.raw)
        }
        .unwrap_or_default();

        let _ = unsafe { device.inner.raw.device_wait_idle() };
        let old_state = self.swapchain.lock().take();
        let old_raw = old_state
            .as_ref()
            .map_or(vk::SwapchainKHR::null(), |s| s.raw);

        let extent = if surf_caps.current_extent.width != u32::MAX {
            surf_caps.current_extent
        } else {
            vk::Extent2D {
                width: config.width.clamp(
                    surf_caps.min_image_extent.width.max(1),
                    surf_caps.max_image_extent.width.max(1),
                ),
                height: config.height.clamp(
                    surf_caps.min_image_extent.height.max(1),
                    surf_caps.max_image_extent.height.max(1),
                ),
            }
        };
        let min_images = (surf_caps.min_image_count + 1).min(if surf_caps.max_image_count == 0 {
            u32::MAX
        } else {
            surf_caps.max_image_count
        });
        let mut usage = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        if config.usage.contains(TextureUsages::COPY_SRC) {
            usage |= vk::ImageUsageFlags::TRANSFER_SRC;
        }
        if config.usage.contains(TextureUsages::COPY_DST) {
            usage |= vk::ImageUsageFlags::TRANSFER_DST;
        }
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(self.raw)
            .min_image_count(min_images)
            .image_format(config.format.to_vk())
            .image_color_space(config.color_space.to_vk())
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(usage)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(surf_caps.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(config.present_mode.to_vk())
            .clipped(true)
            .old_swapchain(old_raw);

        let new_raw = match unsafe { swap_ext.create_swapchain(&info, None) } {
            Ok(s) => s,
            Err(e) => {
                ErrorState::record(
                    &device.inner.errors,
                    Error::Validation {
                        source: format!("{e:?}"),
                        description: format!("vkCreateSwapchainKHR: {e:?}"),
                    },
                );
                return;
            }
        };
        if let Some(old) = old_state {
            unsafe { swap_ext.destroy_swapchain(old.raw, None) };
        }
        let vk_images = unsafe { swap_ext.get_swapchain_images(new_raw) }.unwrap_or_default();
        let images: Vec<Texture> = vk_images
            .iter()
            .map(|&raw| Texture {
                inner: Arc::new(TextureInner {
                    device: device.inner.clone(),
                    raw,
                    allocation: Mutex::new(None),
                    size: Extent3d {
                        width: extent.width,
                        height: extent.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: config.format,
                    usage: config.usage,
                    layout: Mutex::new(vk::ImageLayout::UNDEFINED),
                    owns_image: false,
                    label: Some("Swapchain".into()),
                }),
            })
            .collect();
        *self.swapchain.lock() = Some(SwapchainState {
            raw: new_raw,
            images,
        });
    }

    pub fn get_current_texture(&self) -> CurrentSurfaceTexture {
        let mut guard = self.swapchain.lock();
        let Some(state) = guard.as_mut() else {
            return CurrentSurfaceTexture::Lost;
        };
        let Some(first) = state.images.first() else {
            return CurrentSurfaceTexture::Lost;
        };
        let dev = first.inner.device.clone();
        let Some(swap_ext) = dev.swapchain_ext.as_ref() else {
            return CurrentSurfaceTexture::Lost;
        };
        let acq_fence = unsafe { dev.raw.create_fence(&vk::FenceCreateInfo::default(), None) }
            .unwrap_or(vk::Fence::null());
        let res = unsafe {
            swap_ext.acquire_next_image(state.raw, 2_000_000_000, vk::Semaphore::null(), acq_fence)
        };
        if acq_fence != vk::Fence::null() {
            let _ = unsafe { dev.raw.wait_for_fences(&[acq_fence], true, 2_000_000_000) };
            unsafe { dev.raw.destroy_fence(acq_fence, None) };
        }
        if let Ok((index, suboptimal)) = res {
            // Clear stale layout to UNDEFINED right after swapchain acquire.
            *state.images[index as usize].inner.layout.lock() = vk::ImageLayout::UNDEFINED;
            let tex = SurfaceTexture {
                texture: state.images[index as usize].clone(),
                swapchain: state.raw,
                image_index: index,
                device: dev,
                suboptimal,
                presented: AtomicBool::new(false),
            };
            return if suboptimal {
                CurrentSurfaceTexture::Suboptimal(tex)
            } else {
                CurrentSurfaceTexture::Success(tex)
            };
        }
        match res {
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => CurrentSurfaceTexture::Outdated,
            Err(vk::Result::ERROR_SURFACE_LOST_KHR) => CurrentSurfaceTexture::Lost,
            Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => CurrentSurfaceTexture::Timeout,
            _ => CurrentSurfaceTexture::Lost,
        }
    }

    pub fn raw_handle(&self) -> vk::SurfaceKHR {
        self.raw
    }

    pub fn raw_swapchain(&self) -> Option<vk::SwapchainKHR> {
        self.swapchain.lock().as_ref().map(|s| s.raw)
    }

    pub fn raw_surface_ext(&self) -> &ash::khr::surface::Instance {
        &self.surface_ext
    }
}

pub struct SurfaceTexture {
    pub texture: Texture,
    pub(crate) swapchain: vk::SwapchainKHR,
    pub(crate) image_index: u32,
    pub(crate) device: Arc<DeviceInner>,
    pub suboptimal: bool,
    pub(crate) presented: AtomicBool,
}

impl std::fmt::Debug for SurfaceTexture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SurfaceTexture")
            .field("image_index", &self.image_index)
            .field("suboptimal", &self.suboptimal)
            .finish()
    }
}

impl SurfaceTexture {
    pub fn present(self) {
        if self.presented.swap(true, Ordering::AcqRel) {
            return;
        }
        let Some(swap_ext) = self.device.swapchain_ext.as_ref() else {
            return;
        };
        let fences: Vec<vk::Fence> = self
            .device
            .in_flight
            .lock()
            .iter()
            .map(|f| f.fence)
            .collect();
        if !fences.is_empty() {
            let _ = unsafe { self.device.raw.wait_for_fences(&fences, true, u64::MAX) };
            self.device.flush_completed_fences();
        }
        let swapchains = [self.swapchain];
        let indices = [self.image_index];
        let info = vk::PresentInfoKHR::default()
            .swapchains(&swapchains)
            .image_indices(&indices);
        let q = self.device.queue.lock();
        let _ = unsafe { swap_ext.queue_present(*q, &info) };
    }
}
