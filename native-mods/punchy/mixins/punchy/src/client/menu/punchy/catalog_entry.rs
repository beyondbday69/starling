//! Port of `punchy.client.menu.punchy.CatalogEntry`: one entry of
//! the mix catalog — a pack option for a slot.

//! A catalog entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogEntry {
    pub slot_id: String,
    pub option_id: String,
    pub clip_names: Vec<String>,
}
