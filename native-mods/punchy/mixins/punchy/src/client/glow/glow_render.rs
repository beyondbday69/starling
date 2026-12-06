//! Port of `punchy.client.glow.GlowRender`: the glow pass plan
//! for one held item — split the faces, pick the pipeline, and
//! produce the draw list the host submits after the normal pass
//! (glow faces only, with the glow camera delta). The port is
//! the plan; the host submits the draws.

use super::glow_face_split::{FaceSplit, split_faces};
use super::glow_rules::GlowRules;
use super::glow_shaders::{GlowPipeline, pipeline_for};

/// One item's glow plan.
#[derive(Clone, Debug)]
pub struct GlowPlan {
    pub split: FaceSplit,
    pub pipeline: GlowPipeline,
}

impl GlowPlan {
    /// Whether the plan draws anything.
    pub fn active(&self) -> bool {
        self.pipeline != GlowPipeline::None && !self.split.glow.is_empty()
    }
}

/// Plan the glow pass for an item's faces.
pub fn plan_glow(rules: &GlowRules, item_id: &str, face_textures: &[String]) -> GlowPlan {
    let split = split_faces(rules, item_id, face_textures);
    // The pipeline follows the first glow face's verdict; in
    // practice a model's glow faces share one treatment.
    let pipeline = split
        .glow
        .first()
        .map(|index| pipeline_for(rules.shading(item_id, &face_textures[*index])))
        .unwrap_or(GlowPipeline::None);
    GlowPlan { split, pipeline }
}
