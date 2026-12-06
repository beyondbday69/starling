//! Port of `punchy.client.menu.core.HeldModel`: the held-item model
//! the showcase draws — an item id plus its pose matrices by bone.

use std::collections::BTreeMap;

/// A captured held-item model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeldModel {
    pub item_id: String,
    /// Bone name → column-major 4×4 pose matrix.
    pub bones: BTreeMap<String, [f32; 16]>,
}

impl HeldModel {
    pub fn is_empty(&self) -> bool {
        self.item_id.is_empty()
    }
}
