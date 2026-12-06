//! Port of `punchy.client.glow.GlowShaders`: the shader
//! variant the glow pass uses for a shading verdict — additive
//! glow draws unlit and unshaded; fullbright draws unshaded but
//! normally blended; a shaded verdict keeps the lit pipeline
//! with boosted light. The host maps these names onto its
//! pipeline table.

use super::glow_types::Shading;

/// The glow pipeline for a shading verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlowPipeline {
    /// Additive, unlit, fullbright.
    AdditiveUnlit,
    /// Normal blending, unshaded, fullbright.
    Fullbright,
    /// The lit item pipeline with the glow light boost.
    LitBoosted,
    /// No glow pass for this face set.
    None,
}

pub fn pipeline_for(shading: Shading) -> GlowPipeline {
    if shading.additive {
        GlowPipeline::AdditiveUnlit
    } else if shading.fullbright {
        GlowPipeline::Fullbright
    } else if !shading.shading {
        GlowPipeline::LitBoosted
    } else {
        GlowPipeline::None
    }
}

/// The light value a fullbright pass writes (level 15 in both
/// light channels, packed the way the host's light field is).
pub const FULLBRIGHT_LIGHT: u32 = 0x00F0_00F0;
