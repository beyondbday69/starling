//! Port of `punchy.client.model.ResourcePackGeoRegistry`: the
//! name → geometry registry resource packs fill — a pack's
//! `geo/*.json` files register under their geometry identifiers so
//! item definitions can reference them by name.

use super::bedrock_geo_model::BedrockGeoModel;
use std::collections::HashMap;

/// Parsed geometries by identifier.
#[derive(Clone, Debug, Default)]
pub struct ResourcePackGeoRegistry {
    geometries: HashMap<String, BedrockGeoModel>,
}

impl ResourcePackGeoRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register every geometry in a file's text; returns how many
    /// were added (a repeated identifier replaces the old entry, as
    /// a higher-priority pack overrides in Java).
    pub fn register_file(&mut self, text: &str) -> usize {
        let models = BedrockGeoModel::parse_file(text);
        let count = models.len();
        for model in models {
            self.geometries.insert(model.identifier.clone(), model);
        }
        count
    }

    pub fn get(&self, identifier: &str) -> Option<&BedrockGeoModel> {
        self.geometries.get(identifier)
    }

    pub fn contains(&self, identifier: &str) -> bool {
        self.geometries.contains_key(identifier)
    }

    pub fn clear(&mut self) {
        self.geometries.clear();
    }

    pub fn len(&self) -> usize {
        self.geometries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.geometries.is_empty()
    }
}
