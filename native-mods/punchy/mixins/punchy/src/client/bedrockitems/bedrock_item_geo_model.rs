//! Port of `punchy.client.bedrockitems.BedrockItemGeoModel`: the
//! geometry of one Bedrock item — a `BedrockGeoModel` plus the
//! bind-pose world matrices, kept apart from the player geometry
//! types because item geometries reload with item resources and
//! are addressed by resource id, not by player bone name.

use crate::client::animation::data::mat4::Mat4;
use crate::client::model::bedrock_geo_model::BedrockGeoModel;
use std::collections::HashMap;

/// One item geometry with precomputed bind-pose worlds.
#[derive(Clone, Debug)]
pub struct BedrockItemGeoModel {
    pub model: BedrockGeoModel,
    world: HashMap<String, Mat4>,
}

impl BedrockItemGeoModel {
    pub fn new(model: BedrockGeoModel) -> Self {
        let world = model.world_matrices();
        Self { model, world }
    }

    pub fn parse_file(text: &str) -> Option<Self> {
        BedrockGeoModel::parse_file(text)
            .into_iter()
            .next()
            .map(Self::new)
    }

    pub fn world_matrix(&self, bone: &str) -> Mat4 {
        self.world.get(bone).copied().unwrap_or(Mat4::IDENTITY)
    }

    pub fn has_bone(&self, bone: &str) -> bool {
        self.model.bone(bone).is_some()
    }
}
