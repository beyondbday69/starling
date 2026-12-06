//! Port of `punchy.client.menu.punchy.MixPackList`: the list of
//! packs available to the Mix page.

use super::catalog_entry::CatalogEntry;

/// The mix catalog as the page sees it.
#[derive(Clone, Debug, Default)]
pub struct MixPackList {
    pub entries: Vec<CatalogEntry>,
}

impl MixPackList {
    /// The slot ids in the catalog, in order.
    pub fn slots(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in &self.entries {
            if !out.contains(&e.slot_id) {
                out.push(e.slot_id.clone());
            }
        }
        out
    }

    /// The options for one slot.
    pub fn options(&self, slot_id: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in &self.entries {
            if e.slot_id == slot_id && !out.contains(&e.option_id) {
                out.push(e.option_id.clone());
            }
        }
        out
    }

    /// The clip names an option contributes to a slot.
    pub fn clips(&self, slot_id: &str, option_id: &str) -> Vec<String> {
        self.entries
            .iter()
            .filter(|e| e.slot_id == slot_id && e.option_id == option_id)
            .flat_map(|e| e.clip_names.clone())
            .collect()
    }
}
