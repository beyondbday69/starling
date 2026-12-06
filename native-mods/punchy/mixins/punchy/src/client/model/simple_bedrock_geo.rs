//! Port of `punchy.client.model.SimpleBedrockGeo`: the lightweight
//! geometry holder the first-person path uses — one parsed geometry
//! with its bones by name and bind-pose world matrices precomputed,
//! so the per-frame pose pass is a name lookup, not a tree walk.

use super::bedrock_geo_model::BedrockGeoModel;
use crate::client::animation::data::mat4::Mat4;
use std::collections::HashMap;

/// A single-geometry model for the hand/item path.
#[derive(Clone, Debug)]
pub struct SimpleBedrockGeo {
    pub model: BedrockGeoModel,
    world: HashMap<String, Mat4>,
}

impl SimpleBedrockGeo {
    /// Parse a geometry file and take its first geometry entry (the
    /// bundled files carry exactly one).
    pub fn parse_file(text: &str) -> Option<Self> {
        let model = BedrockGeoModel::parse_file(text).into_iter().next()?;
        Some(Self::new(model))
    }

    pub fn new(model: BedrockGeoModel) -> Self {
        let world = model.world_matrices();
        Self { model, world }
    }

    /// Bind-pose world matrix of a bone, identity when the bone is
    /// not in the model (an animation addressing a missing bone is a
    /// no-op for that bone, as in Java).
    pub fn world_matrix(&self, bone: &str) -> Mat4 {
        self.world.get(bone).copied().unwrap_or(Mat4::IDENTITY)
    }

    pub fn has_bone(&self, bone: &str) -> bool {
        self.model.bone(bone).is_some()
    }
}
