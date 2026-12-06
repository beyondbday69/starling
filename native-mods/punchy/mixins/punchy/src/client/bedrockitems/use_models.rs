//! Port of `punchy.client.bedrockitems.UseModels`: which of a
//! definition's action clips a use of the item plays — the
//! `useItem` clip while the item is being used, the `inspect`
//! clip on inspect, `hand_in`/`hand_out` on equip changes, and
//! `idle` the rest of the time. The mapping is the whole file:
//! Java resolves the action type from the player's current action
//! exactly this way.

use super::bedrock_item_definition::BedrockItemDefinition;

/// The action a held Bedrock item is performing, for clip choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemAction {
    EquipIn,
    EquipOut,
    Idle,
    Using,
    Inspect,
}

impl ItemAction {
    /// The definition's `modelPartsAnimation` type for this action.
    pub fn clip_kind(self) -> &'static str {
        match self {
            ItemAction::EquipIn => "hand_in",
            ItemAction::EquipOut => "hand_out",
            ItemAction::Idle => "idle",
            ItemAction::Using => "useItem",
            ItemAction::Inspect => "inspect",
        }
    }
}

/// The clip a definition assigns to an action, if any.
pub fn clip_for_action(definition: &BedrockItemDefinition, action: ItemAction) -> Option<&str> {
    definition.clip_for(action.clip_kind())
}

/// Whether an action's clip loops: idle loops; hand-in/out, use and
/// inspect play once (Java marks only the idle entry looping).
pub fn loops(action: ItemAction) -> bool {
    action == ItemAction::Idle
}
