//! Port of `punchy.client.menu.punchy.MixSlotRow`: the Mix page's
//! slot row model.

use super::mix_option::MixOption;

/// One slot row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixSlotRow {
    pub slot_id: String,
    pub label_key: String,
    pub options: Vec<MixOption>,
    pub selected: String,
}
