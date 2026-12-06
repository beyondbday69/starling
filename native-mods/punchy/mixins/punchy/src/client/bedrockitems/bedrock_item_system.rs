//! Port of `punchy.client.bedrockitems.BedrockItemSystem`: the
//! Bedrock item subsystem as one object — the definitions of every
//! loaded source, their geometries and animation clips, and the
//! per-hand animation manager. Reload clears and rebuilds all of
//! it, as Java's resource reload does. The bundled punchycake set
//! is loaded by the glue from the mod's assets; pack sources join
//! in Stage 5.

use super::bedrock_item_animation_loader::BedrockItemAnimationLoader;
use super::bedrock_item_animation_manager::BedrockItemAnimationManager;
use super::bedrock_item_definition::BedrockItemDefinition;
use super::bedrock_item_geo_loader::BedrockItemGeoLoader;
use super::pack_item_models::PackItemModels;
use crate::client::animation::punchy_animation_manager::PunchyAnimationManager;
use crate::client::state::Hand;

/// The whole Bedrock item subsystem.
#[derive(Default)]
pub struct BedrockItemSystem {
    sources: Vec<PackItemModels>,
    geo: BedrockItemGeoLoader,
    animations: BedrockItemAnimationLoader,
    manager: BedrockItemAnimationManager,
}

impl BedrockItemSystem {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drop everything (a resource reload).
    pub fn clear(&mut self) {
        self.sources.clear();
        self.geo.clear();
        self.animations.clear();
        self.manager = BedrockItemAnimationManager::new();
    }

    /// Add one source's definitions (parsed from its files).
    pub fn add_source(&mut self, source: PackItemModels) {
        self.sources.push(source);
    }

    /// Load a geometry or animation file under its resource id,
    /// routed by extension, as the Java loaders route by folder.
    pub fn load_file(&mut self, resource: &str, text: &str) {
        if resource.ends_with(".geo.json") {
            self.geo.load(resource, text);
        } else if resource.ends_with(".animation.json") {
            self.animations.load(resource, text);
        }
    }

    /// The definition claiming a held item, across all sources in
    /// load order.
    pub fn definition_for(
        &self,
        item_id: &str,
        custom_name: Option<&str>,
    ) -> Option<&BedrockItemDefinition> {
        self.sources
            .iter()
            .find_map(|source| source.claim(item_id, custom_name))
    }

    /// A hand's held item changed: notify the animation manager.
    pub fn on_item_changed(&mut self, hand: Hand, item_id: &str, custom_name: Option<&str>) {
        let definition = self.definition_for(item_id, custom_name).cloned();
        self.manager
            .on_item_changed(hand, item_id, definition.as_ref());
    }

    /// Advance the item animations one frame.
    pub fn tick(&mut self, dt_seconds: f32, hand: Hand, custom_name: Option<&str>) {
        let item_id = self.manager.state(hand).item_id.clone();
        let definition = self.definition_for(&item_id, custom_name).cloned();
        self.manager
            .tick(dt_seconds, &self.animations, definition.as_ref());
    }

    /// Stage 7: the bedrock sound scan (Java's
    /// `BedrockItemAnimationManager.updateSoundEffects` entry point),
    /// playing through the FP manager's untracked queue.
    pub fn update_sound_effects(&mut self, fp: &mut PunchyAnimationManager) {
        self.manager.update_sound_effects(&self.animations, fp);
    }

    pub fn manager(&self) -> &BedrockItemAnimationManager {
        &self.manager
    }

    pub fn geo_loader(&self) -> &BedrockItemGeoLoader {
        &self.geo
    }

    pub fn animation_loader(&self) -> &BedrockItemAnimationLoader {
        &self.animations
    }

    /// True when any source claims any item (the system is loaded).
    pub fn is_loaded(&self) -> bool {
        !self.sources.is_empty()
    }
}
