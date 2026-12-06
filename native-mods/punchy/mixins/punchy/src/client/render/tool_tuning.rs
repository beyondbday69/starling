//! Port of `punchy.client.render.ToolTuning`: the per-item
//! tuning overrides the resolver consults first — an item id (or
//! kind) may be reclassified by a tuning entry (a pack's or the
//! user's, Stage 5's tuning files), and `ToolKindResolver` asks
//! here before its own rules. The table is data; the built-in
//! table is empty, as Java's is until a pack loads entries.

use crate::client::renderer::layer::vanilla_first_person_item_layer::ToolKind;
use std::collections::HashMap;

/// Tuning overrides: exact item id → kind, and kind → kind
/// remaps, in that precedence.
#[derive(Clone, Debug, Default)]
pub struct ToolTuning {
    by_item: HashMap<String, ToolKind>,
    by_kind: HashMap<ToolKind, ToolKind>,
}

impl ToolTuning {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_item(&mut self, item_id: &str, kind: ToolKind) {
        self.by_item.insert(item_id.to_string(), kind);
    }

    pub fn set_kind(&mut self, from: ToolKind, to: ToolKind) {
        self.by_kind.insert(from, to);
    }

    /// The overridden kind for an item/kind pair, if any entry
    /// claims it (Java's `resolveOverriddenKind`).
    pub fn resolve_overridden_kind(&self, item_id: &str, resolved: ToolKind) -> Option<ToolKind> {
        if let Some(kind) = self.by_item.get(item_id) {
            return Some(*kind);
        }
        self.by_kind.get(&resolved).copied()
    }

    pub fn clear(&mut self) {
        self.by_item.clear();
        self.by_kind.clear();
    }
}
