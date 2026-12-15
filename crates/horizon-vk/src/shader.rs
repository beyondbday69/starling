//! Shader module compilation (WGSL / Naga IR -> SPIR-V via `naga::back::spv`) and Vulkan pipelines.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::sync::Arc;

use ash::vk;

use crate::backend::{Device, DeviceInner};
use crate::error::{Error, ErrorState};
use crate::resources::{BindGroupLayout, PipelineLayout};
use crate::types::{
    BindGroupLayoutDescriptor, BindGroupLayoutEntry, BindingType, BufferBindingType,
    ColorTargetState, ComputePipelineDescriptor, PipelineLayoutDescriptor, PolygonMode,
    RenderPipelineDescriptor, SamplerBindingType, ShaderSource, ShaderStages, StorageTextureAccess,
    TextureFormat, TextureSampleType, TextureViewDimension, VertexStepMode,
};

#[derive(Clone)]
pub enum CompiledSource {
    Naga(Arc<naga::Module>),
    SpirV(Arc<Vec<u32>>),
    Invalid(String),
}

pub(crate) struct ShaderModuleInner {
    pub _device: Arc<DeviceInner>,
    pub source: CompiledSource,
    pub label: Option<String>,
}

#[derive(Clone)]
pub struct ShaderModule {
    pub(crate) inner: Arc<ShaderModuleInner>,
}

impl std::fmt::Debug for ShaderModule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShaderModule")
            .field("ptr", &Arc::as_ptr(&self.inner))
            .field("label", &self.inner.label)
            .finish()
    }
}

impl ShaderModule {
    pub(crate) fn from_descriptor(
        device: &Arc<DeviceInner>,
        desc: &crate::types::ShaderModuleDescriptor<'_>,
    ) -> Self {
        let label = desc.label.map(str::to_owned);
        let source = match &desc.source {
            ShaderSource::Wgsl(src) => match naga::front::wgsl::parse_str(src) {
                Ok(m) => CompiledSource::Naga(Arc::new(m)),
                Err(e) => {
                    let msg = e.emit_to_string(src);
                    ErrorState::record(
                        &device.errors,
                        Error::Validation {
                            source: msg.clone(),
                            description: format!(
                                "WGSL parse error in {}: {msg}",
                                label.as_deref().unwrap_or("<unnamed>")
                            ),
                        },
                    );
                    CompiledSource::Invalid(msg)
                }
            },
            ShaderSource::Naga(m) => CompiledSource::Naga(Arc::new(m.as_ref().clone())),
            ShaderSource::SpirV(words) => CompiledSource::SpirV(Arc::new(words.to_vec())),
        };
        Self {
            inner: Arc::new(ShaderModuleInner {
                _device: device.clone(),
                source,
                label,
            }),
        }
    }
}

pub(crate) struct RenderPipelineInner {
    pub device: Arc<DeviceInner>,
    pub raw: vk::Pipeline,
    pub _layout: crate::resources::PipelineLayout,
    pub layout_raw: vk::PipelineLayout,
    pub set_remap: Vec<Option<u32>>,
}

impl Drop for RenderPipelineInner {
    fn drop(&mut self) {
        if self.raw != vk::Pipeline::null() {
            unsafe { self.device.raw.destroy_pipeline(self.raw, None) };
        }
    }
}

#[derive(Clone)]
pub struct RenderPipeline {
    pub(crate) inner: Arc<RenderPipelineInner>,
}

impl RenderPipeline {
    pub fn get_bind_group_layout(&self, index: u32) -> BindGroupLayout {
        layout_bind_group(&self.inner.device, &self.inner._layout, index)
    }
}

pub(crate) struct ComputePipelineInner {
    pub device: Arc<DeviceInner>,
    pub raw: vk::Pipeline,
    pub _layout: crate::resources::PipelineLayout,
    pub layout_raw: vk::PipelineLayout,
    pub set_remap: Vec<Option<u32>>,
}

impl Drop for ComputePipelineInner {
    fn drop(&mut self) {
        if self.raw != vk::Pipeline::null() {
            unsafe { self.device.raw.destroy_pipeline(self.raw, None) };
        }
    }
}

#[derive(Clone)]
pub struct ComputePipeline {
    pub(crate) inner: Arc<ComputePipelineInner>,
}

impl ComputePipeline {
    pub fn get_bind_group_layout(&self, index: u32) -> BindGroupLayout {
        layout_bind_group(&self.inner.device, &self.inner._layout, index)
    }
}

fn layout_bind_group(
    device: &Arc<DeviceInner>,
    layout: &PipelineLayout,
    index: u32,
) -> BindGroupLayout {
    layout
        .inner
        .bind_group_layouts
        .get(index as usize)
        .and_then(|l| l.clone())
        .unwrap_or_else(|| {
            Device {
                inner: device.clone(),
            }
            .create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("empty"),
                entries: &[],
            })
        })
}

fn naga_storage_format(fmt: naga::StorageFormat) -> TextureFormat {
    match fmt {
        naga::StorageFormat::R8Unorm => TextureFormat::R8Unorm,
        naga::StorageFormat::R8Snorm => TextureFormat::R8Snorm,
        naga::StorageFormat::R8Uint => TextureFormat::R8Uint,
        naga::StorageFormat::R8Sint => TextureFormat::R8Sint,
        naga::StorageFormat::R16Uint => TextureFormat::R16Uint,
        naga::StorageFormat::R16Sint => TextureFormat::R16Sint,
        naga::StorageFormat::R16Float => TextureFormat::R16Float,
        naga::StorageFormat::Rg8Unorm => TextureFormat::Rg8Unorm,
        naga::StorageFormat::Rg8Snorm => TextureFormat::Rg8Snorm,
        naga::StorageFormat::Rg8Uint => TextureFormat::Rg8Uint,
        naga::StorageFormat::Rg8Sint => TextureFormat::Rg8Sint,
        naga::StorageFormat::R32Uint | naga::StorageFormat::R64Uint => TextureFormat::R32Uint,
        naga::StorageFormat::R32Sint => TextureFormat::R32Sint,
        naga::StorageFormat::R32Float => TextureFormat::R32Float,
        naga::StorageFormat::Rg16Uint => TextureFormat::Rg16Uint,
        naga::StorageFormat::Rg16Sint => TextureFormat::Rg16Sint,
        naga::StorageFormat::Rg16Float => TextureFormat::Rg16Float,
        naga::StorageFormat::Rgba8Unorm => TextureFormat::Rgba8Unorm,
        naga::StorageFormat::Rgba8Snorm => TextureFormat::Rgba8Snorm,
        naga::StorageFormat::Rgba8Uint => TextureFormat::Rgba8Uint,
        naga::StorageFormat::Rgba8Sint => TextureFormat::Rgba8Sint,
        naga::StorageFormat::Bgra8Unorm => TextureFormat::Bgra8Unorm,
        naga::StorageFormat::Rgb10a2Uint => TextureFormat::Rgb10a2Uint,
        naga::StorageFormat::Rgb10a2Unorm => TextureFormat::Rgb10a2Unorm,
        naga::StorageFormat::Rg11b10Ufloat => TextureFormat::Rg11b10Ufloat,
        naga::StorageFormat::Rg32Uint => TextureFormat::Rg32Uint,
        naga::StorageFormat::Rg32Sint => TextureFormat::Rg32Sint,
        naga::StorageFormat::Rg32Float => TextureFormat::Rg32Float,
        naga::StorageFormat::Rgba16Uint => TextureFormat::Rgba16Uint,
        naga::StorageFormat::Rgba16Sint => TextureFormat::Rgba16Sint,
        naga::StorageFormat::Rgba16Float => TextureFormat::Rgba16Float,
        naga::StorageFormat::Rgba32Uint => TextureFormat::Rgba32Uint,
        naga::StorageFormat::Rgba32Sint => TextureFormat::Rgba32Sint,
        naga::StorageFormat::Rgba32Float => TextureFormat::Rgba32Float,
        naga::StorageFormat::R16Unorm => TextureFormat::R16Unorm,
        naga::StorageFormat::R16Snorm => TextureFormat::R16Snorm,
        naga::StorageFormat::Rg16Unorm => TextureFormat::Rg16Unorm,
        naga::StorageFormat::Rg16Snorm => TextureFormat::Rg16Snorm,
        naga::StorageFormat::Rgba16Unorm => TextureFormat::Rgba16Unorm,
        naga::StorageFormat::Rgba16Snorm => TextureFormat::Rgba16Snorm,
    }
}

fn naga_binding_type(
    module: &naga::Module,
    space: naga::AddressSpace,
    ty: naga::Handle<naga::Type>,
) -> Option<(BindingType, Option<NonZeroU32>)> {
    let mut count = None;
    let mut inner = &module.types[ty].inner;
    if let naga::TypeInner::BindingArray { base, size } = inner {
        if let naga::ArraySize::Constant(n) = size {
            count = Some(*n);
        }
        inner = &module.types[*base].inner;
    }
    let binding_ty = match space {
        naga::AddressSpace::Uniform => BindingType::Buffer {
            ty: BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        naga::AddressSpace::Storage { access } => BindingType::Buffer {
            ty: BufferBindingType::Storage {
                read_only: !access.contains(naga::StorageAccess::STORE),
            },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        naga::AddressSpace::Handle => match inner {
            naga::TypeInner::Sampler { comparison } => BindingType::Sampler(if *comparison {
                SamplerBindingType::Comparison
            } else {
                SamplerBindingType::Filtering
            }),
            naga::TypeInner::AccelerationStructure { vertex_return } => {
                BindingType::AccelerationStructure {
                    vertex_return: *vertex_return,
                }
            }
            naga::TypeInner::Image {
                dim,
                arrayed,
                class,
            } => {
                let view_dimension = match (*dim, *arrayed) {
                    (naga::ImageDimension::D1, false) => TextureViewDimension::D1,
                    (naga::ImageDimension::D2, false) => TextureViewDimension::D2,
                    (naga::ImageDimension::D2, true) => TextureViewDimension::D2Array,
                    (naga::ImageDimension::D3, false) => TextureViewDimension::D3,
                    (naga::ImageDimension::Cube, false) => TextureViewDimension::Cube,
                    (naga::ImageDimension::Cube, true) => TextureViewDimension::CubeArray,
                    _ => TextureViewDimension::D2,
                };
                match class {
                    naga::ImageClass::Sampled { kind, multi } => BindingType::Texture {
                        sample_type: match kind {
                            naga::ScalarKind::Sint => TextureSampleType::Sint,
                            naga::ScalarKind::Uint => TextureSampleType::Uint,
                            _ => TextureSampleType::Float { filterable: true },
                        },
                        view_dimension,
                        multisampled: *multi,
                    },
                    naga::ImageClass::Depth { multi } => BindingType::Texture {
                        sample_type: TextureSampleType::Depth,
                        view_dimension,
                        multisampled: *multi,
                    },
                    naga::ImageClass::Storage { format, access } => {
                        let st_access = if access.contains(naga::StorageAccess::ATOMIC) {
                            StorageTextureAccess::Atomic
                        } else if access
                            .contains(naga::StorageAccess::LOAD | naga::StorageAccess::STORE)
                        {
                            StorageTextureAccess::ReadWrite
                        } else if access.contains(naga::StorageAccess::LOAD) {
                            StorageTextureAccess::ReadOnly
                        } else {
                            StorageTextureAccess::WriteOnly
                        };
                        BindingType::StorageTexture {
                            access: st_access,
                            format: naga_storage_format(*format),
                            view_dimension,
                        }
                    }
                    naga::ImageClass::External => return None,
                }
            }
            _ => return None,
        },
        _ => return None,
    };
    Some((binding_ty, count))
}

fn derive_pipeline_layout(
    device: &Arc<DeviceInner>,
    stages: &[(ShaderStages, &ShaderModule, naga::ShaderStage, Option<&str>)],
) -> PipelineLayout {
    let mut groups: BTreeMap<u32, BTreeMap<u32, BindGroupLayoutEntry>> = BTreeMap::new();
    for &(vis, shader, naga_stage, requested_ep) in stages {
        let CompiledSource::Naga(module) = &shader.inner.source else {
            continue;
        };
        let Some(ep_name) = find_entry_name(module, naga_stage, requested_ep) else {
            continue;
        };
        let Some(ep_idx) = module
            .entry_points
            .iter()
            .position(|ep| ep.stage == naga_stage && ep.name == ep_name)
        else {
            continue;
        };
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        validator
            .subgroup_operations(naga::valid::SubgroupOperationSet::all())
            .subgroup_stages(naga::valid::ShaderStages::all());
        let Ok(info) = validator.validate(module) else {
            continue;
        };
        let ep_info = info.get_entry_point(ep_idx);
        for (handle, var) in module.global_variables.iter() {
            if ep_info[handle].is_empty() {
                continue;
            }
            let Some(rb) = var.binding else {
                continue;
            };
            let Some((ty, count)) = naga_binding_type(module, var.space, var.ty) else {
                continue;
            };
            let group = groups.entry(rb.group).or_default();
            group
                .entry(rb.binding)
                .and_modify(|existing| existing.visibility |= vis)
                .or_insert(BindGroupLayoutEntry {
                    binding: rb.binding,
                    visibility: vis,
                    ty,
                    count,
                });
        }
    }
    if groups.is_empty() {
        return device.empty_pipeline_layout();
    }
    let dev = Device {
        inner: device.clone(),
    };
    let max_group = *groups.keys().last().unwrap_or(&0);
    let bgls: Vec<Option<BindGroupLayout>> = (0..=max_group)
        .map(|g| {
            groups.get(&g).map(|bindings| {
                let entries: Vec<BindGroupLayoutEntry> = bindings.values().copied().collect();
                dev.create_bind_group_layout(&BindGroupLayoutDescriptor {
                    label: Some("derived"),
                    entries: &entries,
                })
            })
        })
        .collect();
    let refs: Vec<Option<&BindGroupLayout>> = bgls.iter().map(|b| b.as_ref()).collect();
    dev.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("derived"),
        bind_group_layouts: &refs,
        immediate_size: 0,
    })
}

fn find_entry_name(
    module: &naga::Module,
    stage: naga::ShaderStage,
    requested: Option<&str>,
) -> Option<String> {
    match requested {
        Some(name) => module
            .entry_points
            .iter()
            .find(|ep| ep.stage == stage && ep.name == name)
            .map(|ep| ep.name.clone()),
        None => module
            .entry_points
            .iter()
            .find(|ep| ep.stage == stage)
            .map(|ep| ep.name.clone()),
    }
}

fn compile_to_vk_shader_module(
    device: &Arc<DeviceInner>,
    shader: &ShaderModule,
    stage: naga::ShaderStage,
    entry_point: Option<&str>,
    constants: &[(&str, f64)],
    set_remap: &[Option<u32>],
) -> Result<(vk::ShaderModule, String), String> {
    match &shader.inner.source {
        CompiledSource::Invalid(msg) => Err(msg.clone()),
        CompiledSource::SpirV(words) => {
            let name = entry_point.unwrap_or("main").to_owned();
            let words = crate::local_zeroes::apply(words.as_ref().clone());
            let info = vk::ShaderModuleCreateInfo::default().code(&words);
            let module = unsafe { device.raw.create_shader_module(&info, None) }
                .map_err(|e| format!("vkCreateShaderModule failed: {e:?}"))?;
            Ok((module, name))
        }
        CompiledSource::Naga(base_module) => {
            let ep_name = find_entry_name(base_module, stage, entry_point).ok_or_else(|| {
                format!(
                    "entry point {:?} for stage {stage:?} not found in shader {:?}",
                    entry_point, shader.inner.label
                )
            })?;
            let mut constants_map = naga::back::PipelineConstants::default();
            for &(k, v) in constants {
                constants_map.insert(k.to_owned(), v);
            }
            let spv_words = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut validator = naga::valid::Validator::new(
                    naga::valid::ValidationFlags::all(),
                    naga::valid::Capabilities::all(),
                );
                validator
                    .subgroup_operations(naga::valid::SubgroupOperationSet::all())
                    .subgroup_stages(naga::valid::ShaderStages::all());
                let base_info = validator
                    .validate(base_module)
                    .map_err(|e| format!("shader validation error: {e}"))?;

                // `process_overrides` needs the base module's validation info to
                // analyse its expressions, and hands back a compacted module whose
                // own info we re-derive with the subgroup-aware validator above.
                let (module_cow, info): (Cow<'_, naga::Module>, naga::valid::ModuleInfo) =
                    if constants_map.is_empty() {
                        (Cow::Borrowed(base_module.as_ref()), base_info)
                    } else {
                        let (processed, _) = naga::back::pipeline_constants::process_overrides(
                            base_module,
                            &base_info,
                            Some((stage, ep_name.as_str())),
                            &constants_map,
                        )
                        .map_err(|e| format!("pipeline constants error: {e}"))?;
                        let info = validator
                            .validate(processed.as_ref())
                            .map_err(|e| format!("shader validation error: {e}"))?;
                        (processed, info)
                    };
                let module_ref = module_cow.as_ref();
                let info_ref = &info;

                // Map sparse bind group indices onto compact Vulkan descriptor set indices when needed.
                let mut binding_map = BTreeMap::new();
                for (_, var) in module_ref.global_variables.iter() {
                    if let Some(rb) = var.binding
                        && let Some(Some(mapped_group)) = set_remap.get(rb.group as usize)
                        && *mapped_group != rb.group
                    {
                        binding_map.insert(
                            naga::ResourceBinding {
                                group: rb.group,
                                binding: rb.binding,
                            },
                            naga::back::spv::BindingInfo {
                                descriptor_set: *mapped_group,
                                binding: rb.binding,
                                binding_array_size: None,
                            },
                        );
                    }
                }

                let mut opts = device.spv_options.clone();
                opts.binding_map = binding_map;
                let pipe = naga::back::spv::PipelineOptions {
                    shader_stage: stage,
                    entry_point: ep_name.clone(),
                };
                naga::back::spv::write_vec(module_ref, info_ref, &opts, Some(&pipe))
                    .map_err(|e| format!("SPIR-V codegen error: {e}"))
            }))
            .map_err(|panic| {
                let msg = if let Some(s) = panic.downcast_ref::<&str>() {
                    (*s).to_owned()
                } else if let Some(s) = panic.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "naga compiler panic".to_owned()
                };
                format!("SPIR-V compiler panicked: {msg}")
            })??;
            let spv_words = crate::local_zeroes::apply(spv_words);

            let info = vk::ShaderModuleCreateInfo::default().code(&spv_words);
            let module = unsafe { device.raw.create_shader_module(&info, None) }
                .map_err(|e| format!("vkCreateShaderModule failed: {e:?}"))?;
            Ok((module, ep_name))
        }
    }
}

pub(crate) fn create_render_pipeline(
    device: &Arc<DeviceInner>,
    desc: &RenderPipelineDescriptor<'_>,
) -> RenderPipeline {
    let label = desc.label.unwrap_or("render_pipeline");
    let layout = match desc.layout {
        Some(l) => l.clone(),
        None => {
            let mut stages = vec![(
                ShaderStages::VERTEX,
                desc.vertex.module,
                naga::ShaderStage::Vertex,
                desc.vertex.entry_point,
            )];
            if let Some(frag) = &desc.fragment {
                stages.push((
                    ShaderStages::FRAGMENT,
                    frag.module,
                    naga::ShaderStage::Fragment,
                    frag.entry_point,
                ));
            }
            derive_pipeline_layout(device, &stages)
        }
    };
    let set_remap = layout.inner.set_remap.clone();

    let result = (|| -> Result<vk::Pipeline, String> {
        let (vs_mod, vs_name) = compile_to_vk_shader_module(
            device,
            desc.vertex.module,
            naga::ShaderStage::Vertex,
            desc.vertex.entry_point,
            desc.vertex.compilation_options.constants,
            &set_remap,
        )?;
        let vs_cstr = std::ffi::CString::new(vs_name).map_err(|e| e.to_string())?;

        let mut stages = vec![
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(vs_mod)
                .name(&vs_cstr),
        ];

        let mut fs_mod = vk::ShaderModule::null();
        let fs_cstr: Option<std::ffi::CString>;
        let mut color_targets: Vec<Option<ColorTargetState>> = Vec::new();
        if let Some(frag) = &desc.fragment {
            let (m, name) = compile_to_vk_shader_module(
                device,
                frag.module,
                naga::ShaderStage::Fragment,
                frag.entry_point,
                frag.compilation_options.constants,
                &set_remap,
            )?;
            fs_mod = m;
            let cstr = std::ffi::CString::new(name).map_err(|e| e.to_string())?;
            fs_cstr = Some(cstr);
            stages.push(
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(fs_mod)
                    .name(fs_cstr.as_ref().expect("just set")),
            );
            color_targets = frag.targets.to_vec();
        }

        let mut bindings = Vec::new();
        let mut attributes = Vec::new();
        for (slot, maybe_layout) in desc.vertex.buffers.iter().enumerate() {
            let Some(vbl) = maybe_layout else { continue };
            bindings.push(vk::VertexInputBindingDescription {
                binding: slot as u32,
                stride: vbl.array_stride as u32,
                input_rate: match vbl.step_mode {
                    VertexStepMode::Vertex => vk::VertexInputRate::VERTEX,
                    VertexStepMode::Instance => vk::VertexInputRate::INSTANCE,
                },
            });
            for attr in vbl.attributes {
                attributes.push(vk::VertexInputAttributeDescription {
                    location: attr.shader_location,
                    binding: slot as u32,
                    format: attr.format.to_vk(),
                    offset: attr.offset as u32,
                });
            }
        }
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&bindings)
            .vertex_attribute_descriptions(&attributes);

        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(desc.primitive.topology.to_vk())
            .primitive_restart_enable(desc.primitive.strip_index_format.is_some());

        let viewport_state = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);

        let polygon_mode = match desc.primitive.polygon_mode {
            PolygonMode::Fill => vk::PolygonMode::FILL,
            PolygonMode::Line => vk::PolygonMode::LINE,
            PolygonMode::Point => vk::PolygonMode::POINT,
        };
        let depth_bias_enable = desc
            .depth_stencil
            .as_ref()
            .is_some_and(|ds| ds.bias.constant != 0 || ds.bias.slope_scale != 0.0);
        let (bias_const, bias_slope, bias_clamp) =
            desc.depth_stencil.as_ref().map_or((0.0, 0.0, 0.0), |ds| {
                (ds.bias.constant as f32, ds.bias.slope_scale, ds.bias.clamp)
            });
        let rasterization = vk::PipelineRasterizationStateCreateInfo::default()
            .depth_clamp_enable(desc.primitive.unclipped_depth)
            .rasterizer_discard_enable(false)
            .polygon_mode(polygon_mode)
            .cull_mode(
                desc.primitive
                    .cull_mode
                    .map_or(vk::CullModeFlags::NONE, |f| f.to_vk()),
            )
            .front_face(desc.primitive.front_face.to_vk())
            .depth_bias_enable(depth_bias_enable)
            .depth_bias_constant_factor(bias_const)
            .depth_bias_slope_factor(bias_slope)
            .depth_bias_clamp(bias_clamp)
            .line_width(1.0);

        let samples = match desc.multisample.count {
            1 => vk::SampleCountFlags::TYPE_1,
            2 => vk::SampleCountFlags::TYPE_2,
            4 => vk::SampleCountFlags::TYPE_4,
            8 => vk::SampleCountFlags::TYPE_8,
            _ => vk::SampleCountFlags::TYPE_1,
        };
        let multisample = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(samples)
            .alpha_to_coverage_enable(desc.multisample.alpha_to_coverage_enabled);

        let depth_stencil = if let Some(ds) = &desc.depth_stencil {
            vk::PipelineDepthStencilStateCreateInfo::default()
                .depth_test_enable(
                    ds.depth_compare.is_some() || ds.depth_write_enabled == Some(true),
                )
                .depth_write_enable(ds.depth_write_enabled.unwrap_or(false))
                .depth_compare_op(
                    ds.depth_compare
                        .map_or(vk::CompareOp::ALWAYS, |c| c.to_vk()),
                )
                .stencil_test_enable(ds.stencil.is_enabled())
                .front(ds.stencil.front_vk())
                .back(ds.stencil.back_vk())
        } else {
            vk::PipelineDepthStencilStateCreateInfo::default()
        };

        let mut attachments = Vec::with_capacity(color_targets.len());
        let mut color_formats: Vec<Option<TextureFormat>> = Vec::with_capacity(color_targets.len());
        for target in &color_targets {
            match target {
                Some(t) => {
                    color_formats.push(Some(t.format));
                    let mut state = vk::PipelineColorBlendAttachmentState::default()
                        .color_write_mask(t.write_mask.to_vk());
                    if let Some(blend) = &t.blend {
                        state = state
                            .blend_enable(true)
                            .src_color_blend_factor(blend.color.src_factor.to_vk())
                            .dst_color_blend_factor(blend.color.dst_factor.to_vk())
                            .color_blend_op(blend.color.operation.to_vk())
                            .src_alpha_blend_factor(blend.alpha.src_factor.to_vk())
                            .dst_alpha_blend_factor(blend.alpha.dst_factor.to_vk())
                            .alpha_blend_op(blend.alpha.operation.to_vk());
                    }
                    attachments.push(state);
                }
                None => {
                    color_formats.push(None);
                    attachments.push(vk::PipelineColorBlendAttachmentState::default());
                }
            }
        }
        let color_blend =
            vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments);

        let dynamic_states = [
            vk::DynamicState::VIEWPORT,
            vk::DynamicState::SCISSOR,
            vk::DynamicState::BLEND_CONSTANTS,
        ];
        let dynamic_state =
            vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);

        let depth_format = desc.depth_stencil.as_ref().map(|d| d.format);
        let render_pass =
            device.get_compatible_render_pass(&color_formats, depth_format, samples)?;

        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&input_assembly)
            .viewport_state(&viewport_state)
            .rasterization_state(&rasterization)
            .multisample_state(&multisample)
            .depth_stencil_state(&depth_stencil)
            .color_blend_state(&color_blend)
            .dynamic_state(&dynamic_state)
            .layout(layout.inner.raw)
            .render_pass(render_pass)
            .subpass(0);

        let created = unsafe {
            device
                .raw
                .create_graphics_pipelines(device.pipeline_cache, &[info], None)
        };
        unsafe {
            device.raw.destroy_shader_module(vs_mod, None);
            if fs_mod != vk::ShaderModule::null() {
                device.raw.destroy_shader_module(fs_mod, None);
            }
        }
        created
            .map(|v| v[0])
            .map_err(|(_, e)| format!("vkCreateGraphicsPipelines({label}): {e:?}"))
    })();

    let raw = match result {
        Ok(p) => p,
        Err(msg) => {
            ErrorState::record(
                &device.errors,
                Error::Internal {
                    source: msg.clone(),
                    description: msg,
                },
            );
            vk::Pipeline::null()
        }
    };

    RenderPipeline {
        inner: Arc::new(RenderPipelineInner {
            device: device.clone(),
            raw,
            layout_raw: layout.inner.raw,
            _layout: layout,
            set_remap,
        }),
    }
}

pub(crate) fn create_compute_pipeline(
    device: &Arc<DeviceInner>,
    desc: &ComputePipelineDescriptor<'_>,
) -> ComputePipeline {
    let label = desc.label.unwrap_or("compute_pipeline");
    let layout = match desc.layout {
        Some(l) => l.clone(),
        None => derive_pipeline_layout(
            device,
            &[(
                ShaderStages::COMPUTE,
                desc.module,
                naga::ShaderStage::Compute,
                desc.entry_point,
            )],
        ),
    };
    let set_remap = layout.inner.set_remap.clone();

    let result = (|| -> Result<vk::Pipeline, String> {
        let (cs_mod, cs_name) = compile_to_vk_shader_module(
            device,
            desc.module,
            naga::ShaderStage::Compute,
            desc.entry_point,
            desc.compilation_options.constants,
            &set_remap,
        )?;
        let cs_cstr = std::ffi::CString::new(cs_name).map_err(|e| e.to_string())?;
        let stage = vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::COMPUTE)
            .module(cs_mod)
            .name(&cs_cstr);
        let info = vk::ComputePipelineCreateInfo::default()
            .stage(stage)
            .layout(layout.inner.raw);
        let created = unsafe {
            device
                .raw
                .create_compute_pipelines(device.pipeline_cache, &[info], None)
        };
        unsafe { device.raw.destroy_shader_module(cs_mod, None) };
        created
            .map(|v| v[0])
            .map_err(|(_, e)| format!("vkCreateComputePipelines({label}): {e:?}"))
    })();

    let raw = match result {
        Ok(p) => p,
        Err(msg) => {
            ErrorState::record(
                &device.errors,
                Error::Internal {
                    source: msg.clone(),
                    description: msg,
                },
            );
            vk::Pipeline::null()
        }
    };

    ComputePipeline {
        inner: Arc::new(ComputePipelineInner {
            device: device.clone(),
            raw,
            layout_raw: layout.inner.raw,
            _layout: layout,
            set_remap,
        }),
    }
}
