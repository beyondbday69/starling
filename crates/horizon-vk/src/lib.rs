//! Pure raw Vulkan RHI backend built directly on `ash`, `gpu-allocator`, and `naga::back::spv`.
//!
//! Exposes an ergonomic GPU resource/command API for `horizon-client-render`, `horizon-hdr`, and
//! `horizon-mod-render`, keeping all `unsafe` Vulkan FFI isolated inside this crate.

pub mod backend;
pub mod commands;
pub mod error;
pub mod hal;
mod local_zeroes;
pub mod resources;
pub mod shader;
pub mod types;
pub mod util;

pub use raw_window_handle as rwh;

pub use backend::{
    Adapter, AllocationReport, AllocatorReport, Device, Instance, Queue, Surface, SurfaceTexture,
};
pub use commands::{CommandBuffer, CommandEncoder, ComputePass, RenderPass};
pub use error::{Error, ErrorFilter, ErrorScopeGuard};
pub use resources::{
    BindGroup, BindGroupLayout, Blas, Buffer, BufferAsyncError, BufferSlice, BufferView,
    BufferViewMut, PipelineLayout, QuerySet, Sampler, Texture, TextureView, Tlas,
};
pub use shader::{ComputePipeline, RenderPipeline, ShaderModule};
pub use types::*;

/// Builds a `[VertexAttribute; N]` array with sequential byte offsets matching `wgpu::vertex_attr_array!`.
#[macro_export]
macro_rules! vertex_attr_array {
    ($($location:expr => $format:ident),* $(,)?) => {{
        const ATTRS: [$crate::VertexAttribute; $crate::vertex_attr_count!($($location),*)] = {
            let mut offset = 0u64;
            let mut out = [$crate::VertexAttribute {
                format: $crate::VertexFormat::Float32,
                offset: 0,
                shader_location: 0,
            }; $crate::vertex_attr_count!($($location),*)];
            let mut i = 0usize;
            $(
                let fmt = $crate::VertexFormat::$format;
                out[i] = $crate::VertexAttribute {
                    format: fmt,
                    offset,
                    shader_location: $location,
                };
                offset += fmt.size();
                i += 1;
            )*
            let _ = (offset, i);
            out
        };
        ATTRS
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! vertex_attr_count {
    () => { 0usize };
    ($head:expr $(, $tail:expr)*) => { 1usize + $crate::vertex_attr_count!($($tail),*) };
}
