//! Port of `punchy.client.model.ResourcePackItemModelRegistry`: the
//! item-id → model-definition registry resource packs fill — which
//! geometry/texture/animations a pack assigns to an item. The values
//! are the Bedrock item definitions (`client::bedrockitems`); this
//! registry is the lookup the render pass asks first.

use crate::client::bedrockitems::bedrock_item_definition::BedrockItemDefinition;
use std::collections::HashMap;

/// Item definitions by the item id they claim.
#[derive(Clone, Debug, Default)]
pub struct ResourcePackItemModelRegistry {
    by_item: HashMap<String, BedrockItemDefinition>,
}

impl ResourcePackItemModelRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register one definition under every item id it lists.
    pub fn register(&mut self, definition: BedrockItemDefinition) {
        for item in &definition.items {
            self.by_item.insert(item.clone(), definition.clone());
        }
    }

    /// The definition claiming an item, with the custom-name rule
    /// applied: a definition with a `customName` only claims stacks
    /// whose custom name matches (the gift barrel rule).
    pub fn definition_for(
        &self,
        item_id: &str,
        custom_name: Option<&str>,
    ) -> Option<&BedrockItemDefinition> {
        let definition = self.by_item.get(item_id)?;
        match &definition.custom_name {
            Some(wanted) if custom_name != Some(wanted.as_str()) => None,
            _ => Some(definition),
        }
    }

    pub fn clear(&mut self) {
        self.by_item.clear();
    }

    pub fn len(&self) -> usize {
        self.by_item.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_item.is_empty()
    }
}
