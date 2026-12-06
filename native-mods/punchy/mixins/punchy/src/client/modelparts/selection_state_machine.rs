//! Port of `punchy.client.modelparts.SelectionStateMachine`:
//! which model-parts set is selected for a held item — the
//! selection follows the item's definition claim, and a
//! selection only changes on an item change (not per frame), so
//! a set's hand-in plays once per equip.

/// The selection state: the claimed item id, or none.
#[derive(Clone, Debug, Default)]
pub struct SelectionStateMachine {
    selected_item: String,
}

impl SelectionStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Observe the held item; returns the newly selected item id
    /// when the selection changed.
    pub fn observe(&mut self, item_id: &str) -> Option<&str> {
        if self.selected_item == item_id {
            None
        } else {
            self.selected_item = item_id.to_string();
            Some(&self.selected_item)
        }
    }

    pub fn selected(&self) -> &str {
        &self.selected_item
    }
}
