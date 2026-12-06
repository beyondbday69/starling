//! Port of `punchy.client.bedrockitems.PackItemModels`: the
//! collection of Bedrock item definitions one resource source (the
//! bundled punchycake set, or a pack in Stage 5) contributes, and
//! the claim lookup over them. First claim wins, in file order —
//! Java registers pack definitions in load order and an item keeps
//! the first definition that claimed it within one source.

use super::bedrock_item_definition::BedrockItemDefinition;

/// A set of definitions from one source.
#[derive(Clone, Debug, Default)]
pub struct PackItemModels {
    pub definitions: Vec<BedrockItemDefinition>,
}

impl PackItemModels {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse and add one definition file; returns false when the
    /// file is not a usable definition.
    pub fn add_file(&mut self, text: &str) -> bool {
        match BedrockItemDefinition::parse(text) {
            Some(definition) => {
                self.definitions.push(definition);
                true
            }
            None => false,
        }
    }

    pub fn add(&mut self, definition: BedrockItemDefinition) {
        self.definitions.push(definition);
    }

    /// The first definition claiming an item (custom-name rule
    /// applied, as in the registry).
    pub fn claim(
        &self,
        item_id: &str,
        custom_name: Option<&str>,
    ) -> Option<&BedrockItemDefinition> {
        self.definitions.iter().find(|definition| {
            definition.items.iter().any(|item| item == item_id)
                && match &definition.custom_name {
                    Some(wanted) => custom_name == Some(wanted.as_str()),
                    None => true,
                }
        })
    }

    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }
}
