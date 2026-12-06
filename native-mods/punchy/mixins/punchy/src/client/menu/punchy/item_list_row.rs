//! Port of `punchy.client.menu.punchy.ItemListRow`: a row of the
//! item list (blacklist/custom pages).

//! One item row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemListRow {
    pub item_id: String,
    pub selected: bool,
}
