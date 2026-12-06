//! Port of `punchy.client.render.HeldContexts`: the per-hand
//! render contexts collected before the hand pass — for each
//! hand, the held item's id and kind, the side it renders on,
//! and the proxy context (boat/chest/minecart/bucket) when the
//! kind has one. The pose pass and the proxy renderers read the
//! same contexts, so what is posed and what is drawn agree.

use super::tool_kind_resolver::resolve_item_kind;
use super::vanilla_hand::VanillaHand;
use crate::client::renderer::layer::vanilla_first_person_item_layer::ToolKind;
use crate::client::state::{Arm, Hand, ItemSnapshot};

/// One hand's render context.
#[derive(Clone, Debug)]
pub struct HeldContext {
    pub hand: Hand,
    pub side: VanillaHand,
    pub item_id: String,
    pub kind: ToolKind,
    pub empty: bool,
}

impl HeldContext {
    pub fn of(hand: Hand, item: &ItemSnapshot, main_arm: Arm) -> Self {
        let empty = item.id.is_empty() || item.count == 0;
        Self {
            hand,
            side: VanillaHand::of(hand, main_arm),
            item_id: item.id.clone(),
            kind: if empty {
                ToolKind::EmptyHand
            } else {
                resolve_item_kind(&item.id, ToolKind::Other)
            },
            empty,
        }
    }

    /// Whether this hand's item renders through a proxy context.
    pub fn uses_proxy(&self) -> bool {
        self.kind.has_proxy_renderer()
    }
}

/// Both hands' contexts, main first.
pub fn held_contexts(main: &ItemSnapshot, off: &ItemSnapshot, main_arm: Arm) -> [HeldContext; 2] {
    [
        HeldContext::of(Hand::Main, main, main_arm),
        HeldContext::of(Hand::Off, off, main_arm),
    ]
}
