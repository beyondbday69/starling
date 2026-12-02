/// Alpha and texel spacing in the item's silhouette atlas. The solid UV is
/// available to effects that use the same atlas for untextured geometry.
pub trait AlphaMask: Send + Sync {
    fn alpha(&self, u: f32, v: f32) -> u8;
    fn texel(&self) -> f32;

    fn generation(&self) -> u32 {
        0
    }

    fn solid_uv(&self) -> [f32; 2] {
        [0.5, 0.5]
    }
}

struct Opaque;

impl AlphaMask for Opaque {
    fn alpha(&self, _u: f32, _v: f32) -> u8 {
        255
    }

    fn texel(&self) -> f32 {
        1.0 / 1024.0
    }
}

/// Geometry without a silhouette is sampled as fully opaque.
pub const OPAQUE_MASK: &dyn AlphaMask = &Opaque;
