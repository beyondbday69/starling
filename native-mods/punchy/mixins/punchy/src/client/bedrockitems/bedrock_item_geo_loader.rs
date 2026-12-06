//! Port of `punchy.client.bedrockitems.BedrockItemGeoLoader`: loads
//! the geometry files Bedrock item definitions reference, into the
//! geo registry the item renderer reads. In Java the files come
//! through the resource manager; here the caller hands over
//! (resource id, file text) pairs — the glue supplies the bundled
//! files, packs supply theirs in Stage 5's resource pass.

use super::bedrock_item_geo_model::BedrockItemGeoModel;
use crate::client::model::bedrock_geo_model::BedrockGeoModel;
use std::collections::HashMap;

/// Loaded item geometries by resource id.
#[derive(Clone, Debug, Default)]
pub struct BedrockItemGeoLoader {
    models: HashMap<String, BedrockItemGeoModel>,
}

impl BedrockItemGeoLoader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Load one geometry file under a resource id; returns the
    /// geometry identifiers it carried. A file with no geometry
    /// registers nothing.
    pub fn load(&mut self, resource: &str, text: &str) -> Vec<String> {
        let models = BedrockGeoModel::parse_file(text);
        let identifiers: Vec<String> = models.iter().map(|m| m.identifier.clone()).collect();
        if let Some(first) = models.into_iter().next() {
            self.models
                .insert(resource.to_string(), BedrockItemGeoModel::new(first));
        }
        identifiers
    }

    pub fn get(&self, resource: &str) -> Option<&BedrockItemGeoModel> {
        self.models.get(resource)
    }

    pub fn clear(&mut self) {
        self.models.clear();
    }

    pub fn len(&self) -> usize {
        self.models.len()
    }

    pub fn is_empty(&self) -> bool {
        self.models.is_empty()
    }
}
