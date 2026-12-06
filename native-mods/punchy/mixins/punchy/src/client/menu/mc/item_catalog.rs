//! Port of `punchy.client.menu.mc.ItemCatalog`: the item catalog
//! the picker pages list — item ids the host supplies, sorted.

//! Build the catalog from the host's item ids.
pub fn catalog(mut item_ids: Vec<String>) -> Vec<String> {
    item_ids.sort();
    item_ids.dedup();
    item_ids
}

/// Filter the catalog by a substring (the picker's search).
pub fn filter(catalog: &[String], query: &str) -> Vec<String> {
    let q = query.to_lowercase();
    catalog
        .iter()
        .filter(|id| q.is_empty() || id.to_lowercase().contains(&q))
        .cloned()
        .collect()
}
