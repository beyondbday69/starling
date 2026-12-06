//! Port of `punchy.client.replay.ViewedItems`: item stacks by id for
//! the switch-item effects (`left_switch_item_<id>` and friends) —
//! the viewed hands render items the viewed player is not holding,
//! so the stacks are built from the id alone and cached.
//!
//! Java resolved the id through `BuiltInRegistries.ITEM` and fell
//! back to an empty stack for unknown ids. The logic crate has no
//! item registry, so any non-empty id produces a one-count snapshot
//! of that id (documented divergence: an id the game does not know
//! yields a snapshot here where Java yielded empty — the render
//! boundary resolves ids against the real registry in Stage 4b).

use std::collections::HashMap;

use crate::client::state::ItemSnapshot;

#[derive(Clone, Debug, Default)]
pub struct ViewedItems {
    stacks: HashMap<String, ItemSnapshot>,
}

impl ViewedItems {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `stack(id)`: the (cached) one-count stack for an item
    /// id; empty for a blank id.
    pub fn stack(&mut self, id: &str) -> ItemSnapshot {
        let key = id.trim().to_string();
        if let Some(stack) = self.stacks.get(&key) {
            return stack.clone();
        }
        let stack = if key.is_empty() || key == "minecraft:air" {
            ItemSnapshot::default()
        } else {
            ItemSnapshot::of(key.clone())
        };
        self.stacks.insert(key, stack.clone());
        stack
    }
}
