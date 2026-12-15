//! Core Vulkan-mapped value types, descriptors, formats, features, and limits.

use std::borrow::Cow;
use std::num::NonZeroU64;

use ash::vk;

use crate::resources::{
    BindGroupLayout, Blas, Buffer, PipelineLayout, QuerySet, Sampler, TextureView, Tlas,
};
use crate::shader::ShaderModule;

pub const COPY_BUFFER_ALIGNMENT: u64 = 4;
pub const COPY_BYTES_PER_ROW_ALIGNMENT: u32 = 256;
pub const QUERY_RESOLVE_BUFFER_ALIGNMENT: u64 = 256;
pub const MAP_ALIGNMENT: u64 = 8;

/// Wrapper helper matching `BufferSize::new`.
pub struct BufferSize;

impl BufferSize {
    #[allow(clippy::new_ret_no_self)]
    pub const fn new(v: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(v)
    }
}

pub type SubmissionIndex = u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceType {
    Other,
    IntegratedGpu,
    DiscreteGpu,
    VirtualGpu,
    Cpu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Backend {
    Vulkan,
    Metal,
    Dx12,
    Gl,
    BrowserWebGpu,
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct Backends: u32 {
        const VULKAN = 1 << 0;
        const GL = 1 << 1;
        const METAL = 1 << 2;
        const DX12 = 1 << 3;
        const BROWSER_WEBGPU = 1 << 4;
        const PRIMARY = Self::VULKAN.bits() | Self::METAL.bits() | Self::DX12.bits();
        const SECONDARY = Self::GL.bits() | Self::BROWSER_WEBGPU.bits();
    }
}

impl Backends {
    pub fn with_env(self) -> Self {
        Self::VULKAN
    }

    pub fn from_comma_list(_s: &str) -> Self {
        Self::VULKAN
    }
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct InstanceFlags: u32 {
        const DEBUG = 1 << 0;
        const VALIDATION = 1 << 1;
        const VALIDATION_INDIRECT_CALL = 1 << 2;
        const DISCARD_HAL_LABELS = 1 << 3;
        const ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER = 1 << 4;
        const GPU_BASED_VALIDATION = 1 << 5;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Dx12Compiler {
    #[default]
    Fxc,
    StaticDxc,
    DynamicDxc {
        dxc_path: String,
    },
}

impl Dx12Compiler {
    pub fn default_dynamic_dxc() -> Self {
        Self::DynamicDxc {
            dxc_path: "dxcompiler.dll".to_owned(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Dx12BackendOptions {
    pub shader_compiler: Dx12Compiler,
}

#[derive(Clone, Debug, Default)]
pub struct BackendOptions {
    pub dx12: Dx12BackendOptions,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PowerPreference {
    #[default]
    None,
    LowPower,
    HighPerformance,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MemoryHints {
    #[default]
    Performance,
    MemoryUsage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExperimentalFeatures(bool);

impl ExperimentalFeatures {
    pub const fn disabled() -> Self {
        Self(false)
    }

    /// # Safety
    /// Mirrors opt-in for hardware ray-query extensions on the Vulkan device.
    pub const unsafe fn enabled() -> Self {
        Self(true)
    }

    pub const fn is_enabled(self) -> bool {
        self.0
    }
}

impl Default for ExperimentalFeatures {
    fn default() -> Self {
        Self::disabled()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceLostReason {
    Unknown,
    Destroyed,
}

#[derive(Clone, Debug)]
pub enum RequestAdapterError {
    NotFound {
        active_backends: Backends,
        requested_backends: Backends,
        supported_backends: Backends,
        no_fallback_backends: Backends,
        no_adapter_backends: Backends,
        incompatible_surface_backends: Backends,
    },
}

impl std::fmt::Display for RequestAdapterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound { .. } => f.write_str("No suitable Vulkan adapter found"),
        }
    }
}

impl std::error::Error for RequestAdapterError {}

#[derive(Clone, Debug)]
pub struct RequestDeviceError(pub String);

impl std::fmt::Display for RequestDeviceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RequestDeviceError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollType<T = SubmissionIndex> {
    Wait {
        submission_index: Option<T>,
        timeout: Option<std::time::Duration>,
    },
    Poll,
}

impl PollType {
    pub const fn wait_indefinitely() -> Self {
        Self::Wait {
            submission_index: None,
            timeout: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MapMode {
    Read,
    Write,
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct Features: u64 {
        const DEPTH_CLIP_CONTROL = 1 << 0;
        const TIMESTAMP_QUERY = 1 << 1;
        const TIMESTAMP_QUERY_INSIDE_ENCODERS = 1 << 2;
        const TIMESTAMP_QUERY_INSIDE_PASSES = 1 << 3;
        const PIPELINE_STATISTICS_QUERY = 1 << 4;
        const INDIRECT_FIRST_INSTANCE = 1 << 5;
        const MULTI_DRAW_INDIRECT_COUNT = 1 << 6;
        const MAPPABLE_PRIMARY_BUFFERS = 1 << 7;
        const TEXTURE_FORMAT_16BIT_NORM = 1 << 8;
        const TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES = 1 << 9;
        const RG11B10UFLOAT_RENDERABLE = 1 << 10;
        const FLOAT32_FILTERABLE = 1 << 11;
        const FLOAT32_BLENDABLE = 1 << 12;
        const SUBGROUP = 1 << 13;
        const VERTEX_WRITABLE_STORAGE = 1 << 14;
        const CLEAR_TEXTURE = 1 << 15;
        const TEXTURE_ATOMIC = 1 << 16;
        const SHADER_EARLY_DEPTH_TEST = 1 << 17;
        const EXPERIMENTAL_RAY_QUERY = 1 << 18;
        const SHADER_F16 = 1 << 19;
        const PUSH_CONSTANTS = 1 << 20;
    }
}

impl std::fmt::Display for Features {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct DownlevelFlags: u32 {
        const COMPUTE_SHADERS = 1 << 0;
        const FRAGMENT_WRITABLE_STORAGE = 1 << 1;
        const INDIRECT_EXECUTION = 1 << 2;
        const BASE_VERTEX = 1 << 3;
        const INDEPENDENT_BLEND = 1 << 4;
        const VERTEX_STORAGE = 1 << 5;
    }
}

#[derive(Clone, Debug)]
pub struct DownlevelCapabilities {
    pub flags: DownlevelFlags,
}

impl Default for DownlevelCapabilities {
    fn default() -> Self {
        Self {
            flags: DownlevelFlags::all(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    pub max_texture_dimension_1d: u32,
    pub max_texture_dimension_2d: u32,
    pub max_texture_dimension_3d: u32,
    pub max_texture_array_layers: u32,
    pub max_bind_groups: u32,
    pub max_bindings_per_bind_group: u32,
    pub max_dynamic_uniform_buffers_per_pipeline_layout: u32,
    pub max_dynamic_storage_buffers_per_pipeline_layout: u32,
    pub max_sampled_textures_per_shader_stage: u32,
    pub max_samplers_per_shader_stage: u32,
    pub max_storage_buffers_per_shader_stage: u32,
    pub max_storage_textures_per_shader_stage: u32,
    pub max_uniform_buffers_per_shader_stage: u32,
    pub max_uniform_buffer_binding_size: u32,
    pub max_storage_buffer_binding_size: u64,
    pub max_buffer_size: u64,
    pub min_uniform_buffer_offset_alignment: u32,
    pub min_storage_buffer_offset_alignment: u32,
    pub max_vertex_buffers: u32,
    pub max_vertex_attributes: u32,
    pub max_vertex_buffer_array_stride: u32,
    pub max_color_attachments: u32,
    pub max_color_attachment_bytes_per_sample: u32,
    pub max_compute_workgroup_storage_size: u32,
    pub max_compute_invocations_per_workgroup: u32,
    pub max_compute_workgroup_size_x: u32,
    pub max_compute_workgroup_size_y: u32,
    pub max_compute_workgroup_size_z: u32,
    pub max_compute_workgroups_per_dimension: u32,
    pub max_inter_stage_shader_variables: u32,
}

impl Limits {
    pub fn downlevel_defaults() -> Self {
        Self::default()
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_texture_dimension_1d: 8192,
            max_texture_dimension_2d: 8192,
            max_texture_dimension_3d: 2048,
            max_texture_array_layers: 2048,
            max_bind_groups: 4,
            max_bindings_per_bind_group: 1000,
            max_dynamic_uniform_buffers_per_pipeline_layout: 8,
            max_dynamic_storage_buffers_per_pipeline_layout: 4,
            max_sampled_textures_per_shader_stage: 16,
            max_samplers_per_shader_stage: 16,
            max_storage_buffers_per_shader_stage: 8,
            max_storage_textures_per_shader_stage: 4,
            max_uniform_buffers_per_shader_stage: 12,
            max_uniform_buffer_binding_size: 65536,
            max_storage_buffer_binding_size: 128 << 20,
            max_buffer_size: 256 << 20,
            min_uniform_buffer_offset_alignment: 256,
            min_storage_buffer_offset_alignment: 256,
            max_vertex_buffers: 8,
            max_vertex_attributes: 16,
            max_vertex_buffer_array_stride: 2048,
            max_color_attachments: 8,
            max_color_attachment_bytes_per_sample: 32,
            max_compute_workgroup_storage_size: 16384,
            max_compute_invocations_per_workgroup: 256,
            max_compute_workgroup_size_x: 256,
            max_compute_workgroup_size_y: 256,
            max_compute_workgroup_size_z: 64,
            max_compute_workgroups_per_dimension: 65535,
            max_inter_stage_shader_variables: 16,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterInfo {
    pub name: String,
    pub vendor: u32,
    pub device: u32,
    pub device_type: DeviceType,
    pub device_pci_bus_id: String,
    pub driver: String,
    pub driver_info: String,
    pub backend: Backend,
    pub subgroup_min_size: u32,
    pub subgroup_max_size: u32,
    pub transient_saves_memory: Option<bool>,
    pub limit_bucket: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureFormat {
    R8Unorm,
    R8Snorm,
    R8Uint,
    R8Sint,
    R16Uint,
    R16Sint,
    R16Unorm,
    R16Snorm,
    R16Float,
    Rg8Unorm,
    Rg8Snorm,
    Rg8Uint,
    Rg8Sint,
    R32Uint,
    R32Sint,
    R32Float,
    Rg16Uint,
    Rg16Sint,
    Rg16Unorm,
    Rg16Snorm,
    Rg16Float,
    Rgba8Unorm,
    Rgba8UnormSrgb,
    Rgba8Snorm,
    Rgba8Uint,
    Rgba8Sint,
    Bgra8Unorm,
    Bgra8UnormSrgb,
    Rgb9e5Ufloat,
    Rgb10a2Uint,
    Rgb10a2Unorm,
    Rg11b10Ufloat,
    Rg32Uint,
    Rg32Sint,
    Rg32Float,
    Rgba16Uint,
    Rgba16Sint,
    Rgba16Unorm,
    Rgba16Snorm,
    Rgba16Float,
    Rgba32Uint,
    Rgba32Sint,
    Rgba32Float,
    Depth32Float,
    Depth24Plus,
    Depth24PlusStencil8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureSampleType {
    Float { filterable: bool },
    Depth,
    Sint,
    Uint,
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct TextureFormatFeatureFlags: u32 {
        const FILTERABLE = 1 << 0;
        const BLENDABLE = 1 << 1;
        const STORAGE_READ_ONLY = 1 << 2;
        const STORAGE_WRITE_ONLY = 1 << 3;
        const STORAGE_READ_WRITE = 1 << 4;
        const STORAGE_ATOMIC = 1 << 5;
        const MULTISAMPLE_X2 = 1 << 6;
        const MULTISAMPLE_X4 = 1 << 7;
        const MULTISAMPLE_X8 = 1 << 8;
        const MULTISAMPLE_X16 = 1 << 9;
        const MULTISAMPLE_RESOLVE = 1 << 10;
    }
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct TextureUsages: u32 {
        const COPY_SRC = 1 << 0;
        const COPY_DST = 1 << 1;
        const TEXTURE_BINDING = 1 << 2;
        const STORAGE_BINDING = 1 << 3;
        const RENDER_ATTACHMENT = 1 << 4;
        const STORAGE_ATOMIC = 1 << 5;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextureFormatFeatures {
    pub allowed_usages: TextureUsages,
    pub flags: TextureFormatFeatureFlags,
}

impl TextureFormat {
    pub const fn remove_srgb_suffix(self) -> Self {
        match self {
            Self::Rgba8UnormSrgb => Self::Rgba8Unorm,
            Self::Bgra8UnormSrgb => Self::Bgra8Unorm,
            other => other,
        }
    }

    pub const fn is_srgb(self) -> bool {
        matches!(self, Self::Rgba8UnormSrgb | Self::Bgra8UnormSrgb)
    }

    pub const fn is_depth_stencil_format(self) -> bool {
        matches!(
            self,
            Self::Depth32Float | Self::Depth24Plus | Self::Depth24PlusStencil8
        )
    }

    pub const fn block_copy_size(self, _aspect: Option<TextureAspect>) -> Option<u32> {
        Some(match self {
            Self::R8Unorm | Self::R8Snorm | Self::R8Uint | Self::R8Sint => 1,
            Self::R16Uint
            | Self::R16Sint
            | Self::R16Unorm
            | Self::R16Snorm
            | Self::R16Float
            | Self::Rg8Unorm
            | Self::Rg8Snorm
            | Self::Rg8Uint
            | Self::Rg8Sint => 2,
            Self::R32Uint
            | Self::R32Sint
            | Self::R32Float
            | Self::Rg16Uint
            | Self::Rg16Sint
            | Self::Rg16Unorm
            | Self::Rg16Snorm
            | Self::Rg16Float
            | Self::Rgba8Unorm
            | Self::Rgba8UnormSrgb
            | Self::Rgba8Snorm
            | Self::Rgba8Uint
            | Self::Rgba8Sint
            | Self::Bgra8Unorm
            | Self::Bgra8UnormSrgb
            | Self::Rgb9e5Ufloat
            | Self::Rgb10a2Uint
            | Self::Rgb10a2Unorm
            | Self::Rg11b10Ufloat
            | Self::Depth32Float
            | Self::Depth24Plus
            | Self::Depth24PlusStencil8 => 4,
            Self::Rg32Uint
            | Self::Rg32Sint
            | Self::Rg32Float
            | Self::Rgba16Uint
            | Self::Rgba16Sint
            | Self::Rgba16Unorm
            | Self::Rgba16Snorm
            | Self::Rgba16Float => 8,
            Self::Rgba32Uint | Self::Rgba32Sint | Self::Rgba32Float => 16,
        })
    }

    pub const fn target_component_alignment(self) -> Option<u32> {
        Some(match self {
            Self::R8Unorm | Self::R8Snorm | Self::R8Uint | Self::R8Sint => 1,
            Self::R16Uint
            | Self::R16Sint
            | Self::R16Unorm
            | Self::R16Snorm
            | Self::R16Float
            | Self::Rg8Unorm
            | Self::Rg8Snorm
            | Self::Rg8Uint
            | Self::Rg8Sint => 2,
            Self::Depth32Float | Self::Depth24Plus | Self::Depth24PlusStencil8 => return None,
            _ => 4,
        })
    }

    pub const fn target_pixel_byte_cost(self) -> Option<u32> {
        if self.is_depth_stencil_format() {
            return None;
        }
        self.block_copy_size(None)
    }

    pub const fn sample_type(
        self,
        aspect: Option<TextureAspect>,
        features: Option<Features>,
    ) -> Option<TextureSampleType> {
        let f32_filter = match features {
            Some(f) => f.contains(Features::FLOAT32_FILTERABLE),
            None => true,
        };
        Some(match self {
            Self::R8Uint
            | Self::R16Uint
            | Self::Rg8Uint
            | Self::R32Uint
            | Self::Rg16Uint
            | Self::Rgba8Uint
            | Self::Rgb10a2Uint
            | Self::Rg32Uint
            | Self::Rgba16Uint
            | Self::Rgba32Uint => TextureSampleType::Uint,
            Self::R8Sint
            | Self::R16Sint
            | Self::Rg8Sint
            | Self::R32Sint
            | Self::Rg16Sint
            | Self::Rgba8Sint
            | Self::Rg32Sint
            | Self::Rgba16Sint
            | Self::Rgba32Sint => TextureSampleType::Sint,
            Self::Depth32Float | Self::Depth24Plus | Self::Depth24PlusStencil8 => match aspect {
                Some(TextureAspect::DepthOnly) | None => TextureSampleType::Depth,
                Some(_) => TextureSampleType::Float { filterable: false },
            },
            Self::R32Float | Self::Rg32Float | Self::Rgba32Float => TextureSampleType::Float {
                filterable: f32_filter,
            },
            _ => TextureSampleType::Float { filterable: true },
        })
    }

    pub const fn required_features(self) -> Features {
        match self {
            Self::R16Unorm
            | Self::R16Snorm
            | Self::Rg16Unorm
            | Self::Rg16Snorm
            | Self::Rgba16Unorm
            | Self::Rgba16Snorm => Features::TEXTURE_FORMAT_16BIT_NORM,
            Self::Rg11b10Ufloat => Features::RG11B10UFLOAT_RENDERABLE,
            _ => Features::empty(),
        }
    }

    pub fn guaranteed_format_features(self, features: Features) -> TextureFormatFeatures {
        let mut usages =
            TextureUsages::COPY_SRC | TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING;
        let mut flags = TextureFormatFeatureFlags::empty();
        if !self.is_depth_stencil_format() && !matches!(self, Self::Rgb9e5Ufloat) {
            usages |= TextureUsages::RENDER_ATTACHMENT;
        }
        if matches!(
            self,
            Self::R32Uint
                | Self::R32Sint
                | Self::R32Float
                | Self::Rgba8Unorm
                | Self::Rgba8Snorm
                | Self::Rgba8Uint
                | Self::Rgba8Sint
                | Self::Rgba16Uint
                | Self::Rgba16Sint
                | Self::Rgba16Float
                | Self::Rg32Uint
                | Self::Rg32Sint
                | Self::Rg32Float
                | Self::Rgba32Uint
                | Self::Rgba32Sint
                | Self::Rgba32Float
                | Self::R16Float
                | Self::R8Unorm
                | Self::R8Snorm
                | Self::R8Uint
                | Self::R8Sint
                | Self::Rg16Float
                | Self::Rgb10a2Unorm
                | Self::Rg11b10Ufloat
        ) {
            usages |= TextureUsages::STORAGE_BINDING;
            flags |= TextureFormatFeatureFlags::STORAGE_READ_ONLY
                | TextureFormatFeatureFlags::STORAGE_WRITE_ONLY
                | TextureFormatFeatureFlags::STORAGE_READ_WRITE;
        }
        if matches!(self, Self::R32Uint | Self::R32Sint) {
            usages |= TextureUsages::STORAGE_ATOMIC;
            flags |= TextureFormatFeatureFlags::STORAGE_ATOMIC;
        }
        if matches!(
            self.sample_type(None, Some(features)),
            Some(TextureSampleType::Float { filterable: true })
        ) {
            flags |= TextureFormatFeatureFlags::FILTERABLE;
        }
        if !matches!(
            self.sample_type(None, Some(features)),
            Some(TextureSampleType::Uint | TextureSampleType::Sint | TextureSampleType::Depth)
        ) && !self.is_depth_stencil_format()
        {
            let f32_fmt = matches!(self, Self::R32Float | Self::Rg32Float | Self::Rgba32Float);
            if !f32_fmt || features.contains(Features::FLOAT32_BLENDABLE) {
                flags |= TextureFormatFeatureFlags::BLENDABLE;
            }
        }
        TextureFormatFeatures {
            allowed_usages: usages,
            flags,
        }
    }

    pub const fn to_vk(self) -> vk::Format {
        match self {
            Self::R8Unorm => vk::Format::R8_UNORM,
            Self::R8Snorm => vk::Format::R8_SNORM,
            Self::R8Uint => vk::Format::R8_UINT,
            Self::R8Sint => vk::Format::R8_SINT,
            Self::R16Uint => vk::Format::R16_UINT,
            Self::R16Sint => vk::Format::R16_SINT,
            Self::R16Unorm => vk::Format::R16_UNORM,
            Self::R16Snorm => vk::Format::R16_SNORM,
            Self::R16Float => vk::Format::R16_SFLOAT,
            Self::Rg8Unorm => vk::Format::R8G8_UNORM,
            Self::Rg8Snorm => vk::Format::R8G8_SNORM,
            Self::Rg8Uint => vk::Format::R8G8_UINT,
            Self::Rg8Sint => vk::Format::R8G8_SINT,
            Self::R32Uint => vk::Format::R32_UINT,
            Self::R32Sint => vk::Format::R32_SINT,
            Self::R32Float => vk::Format::R32_SFLOAT,
            Self::Rg16Uint => vk::Format::R16G16_UINT,
            Self::Rg16Sint => vk::Format::R16G16_SINT,
            Self::Rg16Unorm => vk::Format::R16G16_UNORM,
            Self::Rg16Snorm => vk::Format::R16G16_SNORM,
            Self::Rg16Float => vk::Format::R16G16_SFLOAT,
            Self::Rgba8Unorm => vk::Format::R8G8B8A8_UNORM,
            Self::Rgba8UnormSrgb => vk::Format::R8G8B8A8_SRGB,
            Self::Rgba8Snorm => vk::Format::R8G8B8A8_SNORM,
            Self::Rgba8Uint => vk::Format::R8G8B8A8_UINT,
            Self::Rgba8Sint => vk::Format::R8G8B8A8_SINT,
            Self::Bgra8Unorm => vk::Format::B8G8R8A8_UNORM,
            Self::Bgra8UnormSrgb => vk::Format::B8G8R8A8_SRGB,
            Self::Rgb9e5Ufloat => vk::Format::E5B9G9R9_UFLOAT_PACK32,
            Self::Rgb10a2Uint => vk::Format::A2B10G10R10_UINT_PACK32,
            Self::Rgb10a2Unorm => vk::Format::A2B10G10R10_UNORM_PACK32,
            Self::Rg11b10Ufloat => vk::Format::B10G11R11_UFLOAT_PACK32,
            Self::Rg32Uint => vk::Format::R32G32_UINT,
            Self::Rg32Sint => vk::Format::R32G32_SINT,
            Self::Rg32Float => vk::Format::R32G32_SFLOAT,
            Self::Rgba16Uint => vk::Format::R16G16B16A16_UINT,
            Self::Rgba16Sint => vk::Format::R16G16B16A16_SINT,
            Self::Rgba16Unorm => vk::Format::R16G16B16A16_UNORM,
            Self::Rgba16Snorm => vk::Format::R16G16B16A16_SNORM,
            Self::Rgba16Float => vk::Format::R16G16B16A16_SFLOAT,
            Self::Rgba32Uint => vk::Format::R32G32B32A32_UINT,
            Self::Rgba32Sint => vk::Format::R32G32B32A32_SINT,
            Self::Rgba32Float => vk::Format::R32G32B32A32_SFLOAT,
            Self::Depth32Float => vk::Format::D32_SFLOAT,
            Self::Depth24Plus => vk::Format::X8_D24_UNORM_PACK32,
            Self::Depth24PlusStencil8 => vk::Format::D24_UNORM_S8_UINT,
        }
    }

    pub const fn from_vk(fmt: vk::Format) -> Option<Self> {
        Some(match fmt {
            vk::Format::R8_UNORM => Self::R8Unorm,
            vk::Format::R8_SNORM => Self::R8Snorm,
            vk::Format::R8_UINT => Self::R8Uint,
            vk::Format::R8_SINT => Self::R8Sint,
            vk::Format::R8G8B8A8_UNORM => Self::Rgba8Unorm,
            vk::Format::R8G8B8A8_SRGB => Self::Rgba8UnormSrgb,
            vk::Format::B8G8R8A8_UNORM => Self::Bgra8Unorm,
            vk::Format::B8G8R8A8_SRGB => Self::Bgra8UnormSrgb,
            vk::Format::A2B10G10R10_UNORM_PACK32 => Self::Rgb10a2Unorm,
            vk::Format::R16G16B16A16_SFLOAT => Self::Rgba16Float,
            vk::Format::D32_SFLOAT => Self::Depth32Float,
            _ => return None,
        })
    }
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct BufferUsages: u32 {
        const MAP_READ = 1 << 0;
        const MAP_WRITE = 1 << 1;
        const COPY_SRC = 1 << 2;
        const COPY_DST = 1 << 3;
        const INDEX = 1 << 4;
        const VERTEX = 1 << 5;
        const UNIFORM = 1 << 6;
        const STORAGE = 1 << 7;
        const INDIRECT = 1 << 8;
        const QUERY_RESOLVE = 1 << 9;
        const BLAS_INPUT = 1 << 10;
        const TLAS_INPUT = 1 << 11;
    }
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    pub struct ShaderStages: u32 {
        const NONE = 0;
        const VERTEX = 1 << 0;
        const FRAGMENT = 1 << 1;
        const COMPUTE = 1 << 2;
        const VERTEX_FRAGMENT = Self::VERTEX.bits() | Self::FRAGMENT.bits();
    }
}

impl ShaderStages {
    pub const fn to_vk(self) -> vk::ShaderStageFlags {
        let mut bits = 0u32;
        if self.contains(Self::VERTEX) {
            bits |= vk::ShaderStageFlags::VERTEX.as_raw();
        }
        if self.contains(Self::FRAGMENT) {
            bits |= vk::ShaderStageFlags::FRAGMENT.as_raw();
        }
        if self.contains(Self::COMPUTE) {
            bits |= vk::ShaderStageFlags::COMPUTE.as_raw();
        }
        vk::ShaderStageFlags::from_raw(bits)
    }
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ColorWrites: u32 {
        const RED = 1 << 0;
        const GREEN = 1 << 1;
        const BLUE = 1 << 2;
        const ALPHA = 1 << 3;
        const COLOR = Self::RED.bits() | Self::GREEN.bits() | Self::BLUE.bits();
        const ALL = Self::COLOR.bits() | Self::ALPHA.bits();
    }
}

impl Default for ColorWrites {
    fn default() -> Self {
        Self::ALL
    }
}

impl ColorWrites {
    pub const fn to_vk(self) -> vk::ColorComponentFlags {
        let mut bits = 0u32;
        if self.contains(Self::RED) {
            bits |= vk::ColorComponentFlags::R.as_raw();
        }
        if self.contains(Self::GREEN) {
            bits |= vk::ColorComponentFlags::G.as_raw();
        }
        if self.contains(Self::BLUE) {
            bits |= vk::ColorComponentFlags::B.as_raw();
        }
        if self.contains(Self::ALPHA) {
            bits |= vk::ColorComponentFlags::A.as_raw();
        }
        vk::ColorComponentFlags::from_raw(bits)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextureDimension {
    D1,
    #[default]
    D2,
    D3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextureViewDimension {
    D1,
    #[default]
    D2,
    D2Array,
    Cube,
    CubeArray,
    D3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextureAspect {
    #[default]
    All,
    StencilOnly,
    DepthOnly,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ImageSubresourceRange {
    pub aspect: TextureAspect,
    pub base_mip_level: u32,
    pub mip_level_count: Option<u32>,
    pub base_array_layer: u32,
    pub array_layer_count: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Extent3d {
    pub width: u32,
    pub height: u32,
    pub depth_or_array_layers: u32,
}

impl Extent3d {
    pub const fn to_vk(self) -> vk::Extent3D {
        vk::Extent3D {
            width: self.width,
            height: self.height,
            depth: self.depth_or_array_layers,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Origin3d {
    pub x: u32,
    pub y: u32,
    pub z: u32,
}

impl Origin3d {
    pub const ZERO: Self = Self { x: 0, y: 0, z: 0 };
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    pub const BLACK: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    pub const WHITE: Self = Self {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    pub const BLUE: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 1.0,
        a: 1.0,
    };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AddressMode {
    #[default]
    ClampToEdge,
    Repeat,
    MirrorRepeat,
}

impl AddressMode {
    pub const fn to_vk(self) -> vk::SamplerAddressMode {
        match self {
            Self::ClampToEdge => vk::SamplerAddressMode::CLAMP_TO_EDGE,
            Self::Repeat => vk::SamplerAddressMode::REPEAT,
            Self::MirrorRepeat => vk::SamplerAddressMode::MIRRORED_REPEAT,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterMode {
    #[default]
    Nearest,
    Linear,
}

impl FilterMode {
    pub const fn to_vk(self) -> vk::Filter {
        match self {
            Self::Nearest => vk::Filter::NEAREST,
            Self::Linear => vk::Filter::LINEAR,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MipmapFilterMode {
    #[default]
    Nearest,
    Linear,
}

impl MipmapFilterMode {
    pub const fn to_vk(self) -> vk::SamplerMipmapMode {
        match self {
            Self::Nearest => vk::SamplerMipmapMode::NEAREST,
            Self::Linear => vk::SamplerMipmapMode::LINEAR,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareFunction {
    Never,
    Less,
    Equal,
    LessEqual,
    Greater,
    NotEqual,
    GreaterEqual,
    Always,
}

impl CompareFunction {
    pub const fn to_vk(self) -> vk::CompareOp {
        match self {
            Self::Never => vk::CompareOp::NEVER,
            Self::Less => vk::CompareOp::LESS,
            Self::Equal => vk::CompareOp::EQUAL,
            Self::LessEqual => vk::CompareOp::LESS_OR_EQUAL,
            Self::Greater => vk::CompareOp::GREATER,
            Self::NotEqual => vk::CompareOp::NOT_EQUAL,
            Self::GreaterEqual => vk::CompareOp::GREATER_OR_EQUAL,
            Self::Always => vk::CompareOp::ALWAYS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendFactor {
    Zero,
    One,
    Src,
    OneMinusSrc,
    SrcAlpha,
    OneMinusSrcAlpha,
    Dst,
    OneMinusDst,
    DstAlpha,
    OneMinusDstAlpha,
    SrcAlphaSaturated,
    Constant,
    OneMinusConstant,
}

impl BlendFactor {
    pub const fn to_vk(self) -> vk::BlendFactor {
        match self {
            Self::Zero => vk::BlendFactor::ZERO,
            Self::One => vk::BlendFactor::ONE,
            Self::Src => vk::BlendFactor::SRC_COLOR,
            Self::OneMinusSrc => vk::BlendFactor::ONE_MINUS_SRC_COLOR,
            Self::SrcAlpha => vk::BlendFactor::SRC_ALPHA,
            Self::OneMinusSrcAlpha => vk::BlendFactor::ONE_MINUS_SRC_ALPHA,
            Self::Dst => vk::BlendFactor::DST_COLOR,
            Self::OneMinusDst => vk::BlendFactor::ONE_MINUS_DST_COLOR,
            Self::DstAlpha => vk::BlendFactor::DST_ALPHA,
            Self::OneMinusDstAlpha => vk::BlendFactor::ONE_MINUS_DST_ALPHA,
            Self::SrcAlphaSaturated => vk::BlendFactor::SRC_ALPHA_SATURATE,
            Self::Constant => vk::BlendFactor::CONSTANT_COLOR,
            Self::OneMinusConstant => vk::BlendFactor::ONE_MINUS_CONSTANT_COLOR,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendOperation {
    #[default]
    Add,
    Subtract,
    ReverseSubtract,
    Min,
    Max,
}

impl BlendOperation {
    pub const fn to_vk(self) -> vk::BlendOp {
        match self {
            Self::Add => vk::BlendOp::ADD,
            Self::Subtract => vk::BlendOp::SUBTRACT,
            Self::ReverseSubtract => vk::BlendOp::REVERSE_SUBTRACT,
            Self::Min => vk::BlendOp::MIN,
            Self::Max => vk::BlendOp::MAX,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlendComponent {
    pub src_factor: BlendFactor,
    pub dst_factor: BlendFactor,
    pub operation: BlendOperation,
}

impl BlendComponent {
    pub const REPLACE: Self = Self {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::Zero,
        operation: BlendOperation::Add,
    };
    pub const OVER: Self = Self {
        src_factor: BlendFactor::SrcAlpha,
        dst_factor: BlendFactor::OneMinusSrcAlpha,
        operation: BlendOperation::Add,
    };
}

impl Default for BlendComponent {
    fn default() -> Self {
        Self::REPLACE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlendState {
    pub color: BlendComponent,
    pub alpha: BlendComponent,
}

impl BlendState {
    pub const REPLACE: Self = Self {
        color: BlendComponent::REPLACE,
        alpha: BlendComponent::REPLACE,
    };
    pub const ALPHA_BLENDING: Self = Self {
        color: BlendComponent {
            src_factor: BlendFactor::SrcAlpha,
            dst_factor: BlendFactor::OneMinusSrcAlpha,
            operation: BlendOperation::Add,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::OneMinusSrcAlpha,
            operation: BlendOperation::Add,
        },
    };
    pub const PREMULTIPLIED_ALPHA_BLENDING: Self = Self {
        color: BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::OneMinusSrcAlpha,
            operation: BlendOperation::Add,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::OneMinusSrcAlpha,
            operation: BlendOperation::Add,
        },
    };
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrimitiveTopology {
    PointList,
    LineList,
    LineStrip,
    #[default]
    TriangleList,
    TriangleStrip,
}

impl PrimitiveTopology {
    pub const fn to_vk(self) -> vk::PrimitiveTopology {
        match self {
            Self::PointList => vk::PrimitiveTopology::POINT_LIST,
            Self::LineList => vk::PrimitiveTopology::LINE_LIST,
            Self::LineStrip => vk::PrimitiveTopology::LINE_STRIP,
            Self::TriangleList => vk::PrimitiveTopology::TRIANGLE_LIST,
            Self::TriangleStrip => vk::PrimitiveTopology::TRIANGLE_STRIP,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrontFace {
    #[default]
    Ccw,
    Cw,
}

impl FrontFace {
    pub const fn to_vk(self) -> vk::FrontFace {
        match self {
            // Standard Y-down Vulkan clip space uses inverted winding relative to GL/WGPU assumptions;
            // keep Ccw -> COUNTER_CLOCKWISE and Cw -> CLOCKWISE matching naga SPIR-V without Y flip.
            Self::Ccw => vk::FrontFace::COUNTER_CLOCKWISE,
            Self::Cw => vk::FrontFace::CLOCKWISE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Front,
    Back,
}

impl Face {
    pub const fn to_vk(self) -> vk::CullModeFlags {
        match self {
            Self::Front => vk::CullModeFlags::FRONT,
            Self::Back => vk::CullModeFlags::BACK,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexFormat {
    Uint16,
    Uint32,
}

impl IndexFormat {
    pub const fn to_vk(self) -> vk::IndexType {
        match self {
            Self::Uint16 => vk::IndexType::UINT16,
            Self::Uint32 => vk::IndexType::UINT32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VertexFormat {
    Uint8x2,
    Uint8x4,
    Sint8x2,
    Sint8x4,
    Unorm8x2,
    Unorm8x4,
    Snorm8x2,
    Snorm8x4,
    Uint16,
    Uint16x2,
    Uint16x4,
    Sint16x2,
    Sint16x4,
    Unorm16x2,
    Unorm16x4,
    Snorm16x2,
    Snorm16x4,
    Float16x2,
    Float16x4,
    Float32,
    Float32x2,
    Float32x3,
    Float32x4,
    Uint32,
    Uint32x2,
    Uint32x3,
    Uint32x4,
    Sint32,
    Sint32x2,
    Sint32x3,
    Sint32x4,
}

impl VertexFormat {
    pub const fn size(self) -> u64 {
        match self {
            Self::Uint8x2 | Self::Sint8x2 | Self::Unorm8x2 | Self::Snorm8x2 | Self::Uint16 => 2,
            Self::Uint8x4
            | Self::Sint8x4
            | Self::Unorm8x4
            | Self::Snorm8x4
            | Self::Uint16x2
            | Self::Sint16x2
            | Self::Unorm16x2
            | Self::Snorm16x2
            | Self::Float16x2
            | Self::Float32
            | Self::Uint32
            | Self::Sint32 => 4,
            Self::Uint16x4
            | Self::Sint16x4
            | Self::Unorm16x4
            | Self::Snorm16x4
            | Self::Float16x4
            | Self::Float32x2
            | Self::Uint32x2
            | Self::Sint32x2 => 8,
            Self::Float32x3 | Self::Uint32x3 | Self::Sint32x3 => 12,
            Self::Float32x4 | Self::Uint32x4 | Self::Sint32x4 => 16,
        }
    }

    pub const fn to_vk(self) -> vk::Format {
        match self {
            Self::Uint8x2 => vk::Format::R8G8_UINT,
            Self::Uint8x4 => vk::Format::R8G8B8A8_UINT,
            Self::Sint8x2 => vk::Format::R8G8_SINT,
            Self::Sint8x4 => vk::Format::R8G8B8A8_SINT,
            Self::Unorm8x2 => vk::Format::R8G8_UNORM,
            Self::Unorm8x4 => vk::Format::R8G8B8A8_UNORM,
            Self::Snorm8x2 => vk::Format::R8G8_SNORM,
            Self::Snorm8x4 => vk::Format::R8G8B8A8_SNORM,
            Self::Uint16 => vk::Format::R16_UINT,
            Self::Uint16x2 => vk::Format::R16G16_UINT,
            Self::Uint16x4 => vk::Format::R16G16B16A16_UINT,
            Self::Sint16x2 => vk::Format::R16G16_SINT,
            Self::Sint16x4 => vk::Format::R16G16B16A16_SINT,
            Self::Unorm16x2 => vk::Format::R16G16_UNORM,
            Self::Unorm16x4 => vk::Format::R16G16B16A16_UNORM,
            Self::Snorm16x2 => vk::Format::R16G16_SNORM,
            Self::Snorm16x4 => vk::Format::R16G16B16A16_SNORM,
            Self::Float16x2 => vk::Format::R16G16_SFLOAT,
            Self::Float16x4 => vk::Format::R16G16B16A16_SFLOAT,
            Self::Float32 => vk::Format::R32_SFLOAT,
            Self::Float32x2 => vk::Format::R32G32_SFLOAT,
            Self::Float32x3 => vk::Format::R32G32B32_SFLOAT,
            Self::Float32x4 => vk::Format::R32G32B32A32_SFLOAT,
            Self::Uint32 => vk::Format::R32_UINT,
            Self::Uint32x2 => vk::Format::R32G32_UINT,
            Self::Uint32x3 => vk::Format::R32G32B32_UINT,
            Self::Uint32x4 => vk::Format::R32G32B32A32_UINT,
            Self::Sint32 => vk::Format::R32_SINT,
            Self::Sint32x2 => vk::Format::R32G32_SINT,
            Self::Sint32x3 => vk::Format::R32G32B32_SINT,
            Self::Sint32x4 => vk::Format::R32G32B32A32_SINT,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VertexStepMode {
    #[default]
    Vertex,
    Instance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexAttribute {
    pub format: VertexFormat,
    pub offset: u64,
    pub shader_location: u32,
}

#[derive(Clone, Debug)]
pub struct VertexBufferLayout<'a> {
    pub array_stride: u64,
    pub step_mode: VertexStepMode,
    pub attributes: &'a [VertexAttribute],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PresentMode {
    AutoVsync,
    AutoNoVsync,
    Fifo,
    FifoRelaxed,
    Immediate,
    Mailbox,
}

impl PresentMode {
    pub const fn to_vk(self) -> vk::PresentModeKHR {
        match self {
            Self::AutoVsync | Self::Fifo => vk::PresentModeKHR::FIFO,
            Self::FifoRelaxed => vk::PresentModeKHR::FIFO_RELAXED,
            Self::Immediate | Self::AutoNoVsync => vk::PresentModeKHR::IMMEDIATE,
            Self::Mailbox => vk::PresentModeKHR::MAILBOX,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CompositeAlphaMode {
    #[default]
    Auto,
    Opaque,
    PreMultiplied,
    PostMultiplied,
    Inherit,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SurfaceColorSpace {
    #[default]
    Srgb,
    Bt2100Pq,
    Bt2100Hlg,
    ExtendedSrgbLinear,
}

impl SurfaceColorSpace {
    pub const fn to_vk(self) -> vk::ColorSpaceKHR {
        match self {
            Self::Srgb => vk::ColorSpaceKHR::SRGB_NONLINEAR,
            Self::Bt2100Pq => vk::ColorSpaceKHR::HDR10_ST2084_EXT,
            Self::Bt2100Hlg => vk::ColorSpaceKHR::HDR10_HLG_EXT,
            Self::ExtendedSrgbLinear => vk::ColorSpaceKHR::EXTENDED_SRGB_LINEAR_EXT,
        }
    }
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct SurfaceColorSpaces: u32 {
        const SRGB = 1 << 0;
        const BT2100_PQ = 1 << 1;
        const BT2100_HLG = 1 << 2;
        const EXTENDED_SRGB_LINEAR = 1 << 3;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceFormatCapabilities {
    pub format: TextureFormat,
    pub color_spaces: SurfaceColorSpaces,
}

#[derive(Clone, Debug, Default)]
pub struct SurfaceCapabilities {
    pub formats: Vec<TextureFormat>,
    pub present_modes: Vec<PresentMode>,
    pub alpha_modes: Vec<CompositeAlphaMode>,
    pub usages: TextureUsages,
    pub format_capabilities: Vec<SurfaceFormatCapabilities>,
}

impl SurfaceCapabilities {
    pub fn color_spaces(&self, format: TextureFormat) -> SurfaceColorSpaces {
        self.format_capabilities
            .iter()
            .find(|c| c.format == format)
            .map_or(SurfaceColorSpaces::empty(), |c| c.color_spaces)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DisplayCoarseRange {
    pub high_dynamic_range: Option<bool>,
    pub min_luminance: f32,
    pub max_luminance: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DisplayLuminance {
    pub max_nits: Option<f32>,
    pub sdr_white_nits: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DisplayHeadroom {
    pub current: Option<f32>,
    pub potential: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DisplayHdrInfo {
    pub coarse: Option<DisplayCoarseRange>,
    pub luminance: Option<DisplayLuminance>,
    pub headroom: Option<DisplayHeadroom>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SurfaceConfiguration {
    pub usage: TextureUsages,
    pub format: TextureFormat,
    pub width: u32,
    pub height: u32,
    pub present_mode: PresentMode,
    pub desired_maximum_frame_latency: u32,
    pub alpha_mode: CompositeAlphaMode,
    pub view_formats: Vec<TextureFormat>,
    pub color_space: SurfaceColorSpace,
}

#[derive(Debug)]
pub enum CurrentSurfaceTexture {
    Success(crate::backend::SurfaceTexture),
    Suboptimal(crate::backend::SurfaceTexture),
    Timeout,
    Occluded,
    Outdated,
    Lost,
    Validation,
}

pub struct InstanceDescriptor {
    pub backends: Backends,
    pub flags: InstanceFlags,
    pub backend_options: BackendOptions,
    pub display: Option<Box<dyn crate::rwh::HasDisplayHandle + Send + Sync>>,
}

impl Default for InstanceDescriptor {
    fn default() -> Self {
        Self::new_without_display_handle()
    }
}

impl InstanceDescriptor {
    pub fn new_without_display_handle() -> Self {
        Self {
            backends: Backends::VULKAN,
            flags: InstanceFlags::empty(),
            backend_options: BackendOptions::default(),
            display: None,
        }
    }

    pub fn new_with_display_handle(
        handle: Box<dyn crate::rwh::HasDisplayHandle + Send + Sync>,
    ) -> Self {
        Self {
            display: Some(handle),
            ..Self::new_without_display_handle()
        }
    }

    pub fn with_display_handle(
        mut self,
        handle: Box<dyn crate::rwh::HasDisplayHandle + Send + Sync>,
    ) -> Self {
        self.display = Some(handle);
        self
    }

    pub fn with_env(self) -> Self {
        self
    }
}

#[derive(Default)]
pub struct RequestAdapterOptions<'a, 'b> {
    pub power_preference: PowerPreference,
    pub force_fallback_adapter: bool,
    pub compatible_surface: Option<&'a crate::backend::Surface<'b>>,
}

#[derive(Clone, Debug, Default)]
pub struct DeviceDescriptor<'a> {
    pub label: Option<&'a str>,
    pub required_features: Features,
    pub required_limits: Limits,
    pub experimental_features: ExperimentalFeatures,
    pub memory_hints: MemoryHints,
    pub trace: Trace,
}

#[derive(Clone, Debug, Default)]
pub enum Trace {
    #[default]
    Off,
}

#[derive(Clone, Debug)]
pub struct BufferDescriptor<'a> {
    pub label: Option<&'a str>,
    pub size: u64,
    pub usage: BufferUsages,
    pub mapped_at_creation: bool,
}

#[derive(Clone, Debug)]
pub struct TextureDescriptor<'a> {
    pub label: Option<&'a str>,
    pub size: Extent3d,
    pub mip_level_count: u32,
    pub sample_count: u32,
    pub dimension: TextureDimension,
    pub format: TextureFormat,
    pub usage: TextureUsages,
    pub view_formats: &'a [TextureFormat],
}

#[derive(Clone, Debug, Default)]
pub struct TextureViewDescriptor<'a> {
    pub label: Option<&'a str>,
    pub format: Option<TextureFormat>,
    pub dimension: Option<TextureViewDimension>,
    pub usage: Option<TextureUsages>,
    pub aspect: TextureAspect,
    pub base_mip_level: u32,
    pub mip_level_count: Option<u32>,
    pub base_array_layer: u32,
    pub array_layer_count: Option<u32>,
}

#[derive(Clone, Debug)]
pub struct SamplerDescriptor<'a> {
    pub label: Option<&'a str>,
    pub address_mode_u: AddressMode,
    pub address_mode_v: AddressMode,
    pub address_mode_w: AddressMode,
    pub mag_filter: FilterMode,
    pub min_filter: FilterMode,
    pub mipmap_filter: MipmapFilterMode,
    pub lod_min_clamp: f32,
    pub lod_max_clamp: f32,
    pub compare: Option<CompareFunction>,
    pub anisotropy_clamp: u16,
    pub border_color: Option<SamplerBorderColor>,
}

impl Default for SamplerDescriptor<'_> {
    fn default() -> Self {
        Self {
            label: None,
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            address_mode_w: AddressMode::ClampToEdge,
            mag_filter: FilterMode::Nearest,
            min_filter: FilterMode::Nearest,
            mipmap_filter: MipmapFilterMode::Nearest,
            lod_min_clamp: 0.0,
            lod_max_clamp: 32.0,
            compare: None,
            anisotropy_clamp: 1,
            border_color: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SamplerBorderColor {
    TransparentBlack,
    OpaqueBlack,
    OpaqueWhite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferBindingType {
    Uniform,
    Storage { read_only: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SamplerBindingType {
    Filtering,
    NonFiltering,
    Comparison,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageTextureAccess {
    WriteOnly,
    ReadOnly,
    ReadWrite,
    Atomic,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BindingType {
    Buffer {
        ty: BufferBindingType,
        has_dynamic_offset: bool,
        min_binding_size: Option<NonZeroU64>,
    },
    Sampler(SamplerBindingType),
    Texture {
        sample_type: TextureSampleType,
        view_dimension: TextureViewDimension,
        multisampled: bool,
    },
    StorageTexture {
        access: StorageTextureAccess,
        format: TextureFormat,
        view_dimension: TextureViewDimension,
    },
    AccelerationStructure {
        vertex_return: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BindGroupLayoutEntry {
    pub binding: u32,
    pub visibility: ShaderStages,
    pub ty: BindingType,
    pub count: Option<std::num::NonZeroU32>,
}

#[derive(Clone, Debug)]
pub struct BindGroupLayoutDescriptor<'a> {
    pub label: Option<&'a str>,
    pub entries: &'a [BindGroupLayoutEntry],
}

#[derive(Clone, Debug)]
pub struct BufferBinding<'a> {
    pub buffer: &'a Buffer,
    pub offset: u64,
    pub size: Option<NonZeroU64>,
}

#[derive(Clone)]
pub enum BindingResource<'a> {
    Buffer(BufferBinding<'a>),
    BufferArray(&'a [BufferBinding<'a>]),
    Sampler(&'a Sampler),
    SamplerArray(&'a [&'a Sampler]),
    TextureView(&'a TextureView),
    TextureViewArray(&'a [&'a TextureView]),
    AccelerationStructure(&'a Tlas),
}

#[derive(Clone)]
pub struct BindGroupEntry<'a> {
    pub binding: u32,
    pub resource: BindingResource<'a>,
}

#[derive(Clone)]
pub struct BindGroupDescriptor<'a> {
    pub label: Option<&'a str>,
    pub layout: &'a BindGroupLayout,
    pub entries: &'a [BindGroupEntry<'a>],
}

#[derive(Clone, Debug, Default)]
pub struct PipelineLayoutDescriptor<'a> {
    pub label: Option<&'a str>,
    pub bind_group_layouts: &'a [Option<&'a BindGroupLayout>],
    pub immediate_size: u32,
}

#[derive(Clone, Debug)]
pub enum ShaderSource<'a> {
    Wgsl(Cow<'a, str>),
    Naga(Cow<'a, naga::Module>),
    SpirV(Cow<'a, [u32]>),
}

#[derive(Clone, Debug)]
pub struct ShaderModuleDescriptor<'a> {
    pub label: Option<&'a str>,
    pub source: ShaderSource<'a>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PipelineCompilationOptions<'a> {
    pub constants: &'a [(&'a str, f64)],
    pub zero_initialize_workgroup_memory: bool,
}

#[derive(Clone, Debug)]
pub struct VertexState<'a> {
    pub module: &'a ShaderModule,
    pub entry_point: Option<&'a str>,
    pub compilation_options: PipelineCompilationOptions<'a>,
    pub buffers: &'a [Option<VertexBufferLayout<'a>>],
}

#[derive(Clone, Debug)]
pub struct ColorTargetState {
    pub format: TextureFormat,
    pub blend: Option<BlendState>,
    pub write_mask: ColorWrites,
}

impl From<TextureFormat> for ColorTargetState {
    fn from(format: TextureFormat) -> Self {
        Self {
            format,
            blend: None,
            write_mask: ColorWrites::ALL,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FragmentState<'a> {
    pub module: &'a ShaderModule,
    pub entry_point: Option<&'a str>,
    pub compilation_options: PipelineCompilationOptions<'a>,
    pub targets: &'a [Option<ColorTargetState>],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PrimitiveState {
    pub topology: PrimitiveTopology,
    pub strip_index_format: Option<IndexFormat>,
    pub front_face: FrontFace,
    pub cull_mode: Option<Face>,
    pub unclipped_depth: bool,
    pub polygon_mode: PolygonMode,
    pub conservative: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PolygonMode {
    #[default]
    Fill,
    Line,
    Point,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DepthBiasState {
    pub constant: i32,
    pub slope_scale: f32,
    pub clamp: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StencilState {
    pub front: StencilFaceState,
    pub back: StencilFaceState,
    pub read_mask: u32,
    pub write_mask: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StencilFaceState {
    pub compare: CompareFunction,
    pub fail_op: StencilOperation,
    pub depth_fail_op: StencilOperation,
    pub pass_op: StencilOperation,
}

impl Default for StencilFaceState {
    fn default() -> Self {
        Self {
            compare: CompareFunction::Always,
            fail_op: StencilOperation::Keep,
            depth_fail_op: StencilOperation::Keep,
            pass_op: StencilOperation::Keep,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StencilOperation {
    #[default]
    Keep,
    Zero,
    Replace,
    Invert,
    IncrementClamp,
    DecrementClamp,
    IncrementWrap,
    DecrementWrap,
}

impl StencilOperation {
    pub(crate) fn to_vk(self) -> vk::StencilOp {
        match self {
            Self::Keep => vk::StencilOp::KEEP,
            Self::Zero => vk::StencilOp::ZERO,
            Self::Replace => vk::StencilOp::REPLACE,
            Self::Invert => vk::StencilOp::INVERT,
            Self::IncrementClamp => vk::StencilOp::INCREMENT_AND_CLAMP,
            Self::DecrementClamp => vk::StencilOp::DECREMENT_AND_CLAMP,
            Self::IncrementWrap => vk::StencilOp::INCREMENT_AND_WRAP,
            Self::DecrementWrap => vk::StencilOp::DECREMENT_AND_WRAP,
        }
    }
}

impl StencilState {
    pub(crate) fn is_enabled(&self) -> bool {
        self.write_mask != 0
            || self.front != StencilFaceState::default()
            || self.back != StencilFaceState::default()
    }

    pub(crate) fn front_vk(&self) -> vk::StencilOpState {
        self.front.to_vk(self.read_mask, self.write_mask)
    }

    pub(crate) fn back_vk(&self) -> vk::StencilOpState {
        self.back.to_vk(self.read_mask, self.write_mask)
    }
}

impl StencilFaceState {
    pub(crate) fn to_vk(self, compare_mask: u32, write_mask: u32) -> vk::StencilOpState {
        vk::StencilOpState::default()
            .fail_op(self.fail_op.to_vk())
            .pass_op(self.pass_op.to_vk())
            .depth_fail_op(self.depth_fail_op.to_vk())
            .compare_op(self.compare.to_vk())
            .compare_mask(compare_mask)
            .write_mask(write_mask)
    }
}

#[derive(Clone, Debug)]
pub struct DepthStencilState {
    pub format: TextureFormat,
    pub depth_write_enabled: Option<bool>,
    pub depth_compare: Option<CompareFunction>,
    pub stencil: StencilState,
    pub bias: DepthBiasState,
}

#[derive(Clone, Copy, Debug)]
pub struct MultisampleState {
    pub count: u32,
    pub mask: u64,
    pub alpha_to_coverage_enabled: bool,
}

impl Default for MultisampleState {
    fn default() -> Self {
        Self {
            count: 1,
            mask: !0,
            alpha_to_coverage_enabled: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RenderPipelineDescriptor<'a> {
    pub label: Option<&'a str>,
    pub layout: Option<&'a PipelineLayout>,
    pub vertex: VertexState<'a>,
    pub primitive: PrimitiveState,
    pub depth_stencil: Option<DepthStencilState>,
    pub multisample: MultisampleState,
    pub fragment: Option<FragmentState<'a>>,
    pub multiview_mask: Option<std::num::NonZeroU32>,
    pub cache: Option<&'a PipelineCache>,
}

#[derive(Clone, Debug)]
pub struct ComputePipelineDescriptor<'a> {
    pub label: Option<&'a str>,
    pub layout: Option<&'a PipelineLayout>,
    pub module: &'a ShaderModule,
    pub entry_point: Option<&'a str>,
    pub compilation_options: PipelineCompilationOptions<'a>,
    pub cache: Option<&'a PipelineCache>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PipelineCache;

#[derive(Clone, Debug, Default)]
pub struct CommandEncoderDescriptor<'a> {
    pub label: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadOp<V> {
    Clear(V),
    Load,
}

impl<V: Default> Default for LoadOp<V> {
    fn default() -> Self {
        Self::Clear(V::default())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StoreOp {
    #[default]
    Store,
    Discard,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Operations<V> {
    pub load: LoadOp<V>,
    pub store: StoreOp,
}

#[derive(Clone)]
pub struct RenderPassColorAttachment<'a> {
    pub view: &'a TextureView,
    pub depth_slice: Option<u32>,
    pub resolve_target: Option<&'a TextureView>,
    pub ops: Operations<Color>,
}

#[derive(Clone)]
pub struct RenderPassDepthStencilAttachment<'a> {
    pub view: &'a TextureView,
    pub depth_ops: Option<Operations<f32>>,
    pub stencil_ops: Option<Operations<u32>>,
}

#[derive(Clone)]
pub struct RenderPassTimestampWrites<'a> {
    pub query_set: &'a QuerySet,
    pub beginning_of_pass_write_index: Option<u32>,
    pub end_of_pass_write_index: Option<u32>,
}

#[derive(Clone, Default)]
pub struct RenderPassDescriptor<'a> {
    pub label: Option<&'a str>,
    pub color_attachments: &'a [Option<RenderPassColorAttachment<'a>>],
    pub depth_stencil_attachment: Option<RenderPassDepthStencilAttachment<'a>>,
    pub timestamp_writes: Option<RenderPassTimestampWrites<'a>>,
    pub occlusion_query_set: Option<&'a QuerySet>,
    pub multiview_mask: Option<std::num::NonZeroU32>,
}

#[derive(Clone)]
pub struct ComputePassTimestampWrites<'a> {
    pub query_set: &'a QuerySet,
    pub beginning_of_pass_write_index: Option<u32>,
    pub end_of_pass_write_index: Option<u32>,
}

#[derive(Clone, Default)]
pub struct ComputePassDescriptor<'a> {
    pub label: Option<&'a str>,
    pub timestamp_writes: Option<ComputePassTimestampWrites<'a>>,
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct PipelineStatisticsTypes: u32 {
        const VERTEX_SHADER_INVOCATIONS = 1 << 0;
        const CLIPPER_INVOCATIONS = 1 << 1;
        const CLIPPER_PRIMITIVES_OUT = 1 << 2;
        const FRAGMENT_SHADER_INVOCATIONS = 1 << 3;
        const COMPUTE_SHADER_INVOCATIONS = 1 << 4;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryType {
    Occlusion,
    PipelineStatistics(PipelineStatisticsTypes),
    Timestamp,
}

#[derive(Clone, Debug)]
pub struct QuerySetDescriptor<'a> {
    pub label: Option<&'a str>,
    pub ty: QueryType,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TexelCopyBufferLayout {
    pub offset: u64,
    pub bytes_per_row: Option<u32>,
    pub rows_per_image: Option<u32>,
}

#[derive(Clone, Copy)]
pub struct TexelCopyBufferInfo<'a> {
    pub buffer: &'a Buffer,
    pub layout: TexelCopyBufferLayout,
}

#[derive(Clone, Copy)]
pub struct TexelCopyTextureInfo<'a> {
    pub texture: &'a crate::resources::Texture,
    pub mip_level: u32,
    pub origin: Origin3d,
    pub aspect: TextureAspect,
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct AccelerationStructureFlags: u8 {
        const ALLOW_UPDATE = 1 << 0;
        const ALLOW_COMPACTION = 1 << 1;
        const PREFER_FAST_TRACE = 1 << 2;
        const PREFER_FAST_BUILD = 1 << 3;
        const LOW_MEMORY = 1 << 4;
        const USE_TRANSFORM = 1 << 5;
        const ALLOW_RAY_HIT_VERTEX_RETURN = 1 << 6;
    }
}

bitflags::bitflags! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct AccelerationStructureGeometryFlags: u8 {
        const OPAQUE = 1 << 0;
        const NO_DUPLICATE_ANY_HIT_INVOCATION = 1 << 1;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccelerationStructureUpdateMode {
    Build,
    PreferUpdate,
}

#[derive(Clone, Debug)]
pub struct CreateBlasDescriptor<'a> {
    pub label: Option<&'a str>,
    pub flags: AccelerationStructureFlags,
    pub update_mode: AccelerationStructureUpdateMode,
}

#[derive(Clone, Debug)]
pub struct BlasTriangleGeometrySizeDescriptor {
    pub vertex_format: VertexFormat,
    pub vertex_count: u32,
    pub index_format: Option<IndexFormat>,
    pub index_count: Option<u32>,
    pub flags: AccelerationStructureGeometryFlags,
}

#[derive(Clone, Debug)]
pub enum BlasGeometrySizeDescriptors {
    Triangles {
        descriptors: Vec<BlasTriangleGeometrySizeDescriptor>,
    },
}

pub struct BlasTriangleGeometry<'a> {
    pub size: &'a BlasTriangleGeometrySizeDescriptor,
    pub vertex_buffer: &'a Buffer,
    pub first_vertex: u32,
    pub vertex_stride: u64,
    pub index_buffer: Option<&'a Buffer>,
    pub first_index: Option<u32>,
    pub transform_buffer: Option<&'a Buffer>,
    pub transform_buffer_offset: Option<u64>,
}

pub enum BlasGeometries<'a> {
    TriangleGeometries(Vec<BlasTriangleGeometry<'a>>),
}

pub struct BlasBuildEntry<'a> {
    pub blas: &'a Blas,
    pub geometry: BlasGeometries<'a>,
}

#[derive(Clone, Debug)]
pub struct CreateTlasDescriptor<'a> {
    pub label: Option<&'a str>,
    pub max_instances: u32,
    pub flags: AccelerationStructureFlags,
    pub update_mode: AccelerationStructureUpdateMode,
}

#[derive(Clone)]
pub struct TlasInstance {
    pub(crate) blas_device_address: u64,
    pub transform: [f32; 12],
    pub custom_data: u32,
    pub mask: u8,
    pub _keep_alive: Option<Blas>,
}

impl TlasInstance {
    pub fn new(blas: &Blas, transform: [f32; 12], custom_data: u32, mask: u8) -> Self {
        Self {
            blas_device_address: blas.device_address(),
            transform,
            custom_data,
            mask,
            _keep_alive: Some(blas.clone()),
        }
    }
}
