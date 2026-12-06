//! Port of `punchy.client.menu.core.ui.Rows`: helpers over row
//! lists (filtering by search, finding by id).

use crate::client::menu::api::row_spec::RowSpec;

/// Rows matching a search query.
pub fn filter<'a>(rows: &[&'a RowSpec], query: &str) -> Vec<&'a RowSpec> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return rows.to_vec();
    }
    rows.iter()
        .copied()
        .filter(|r| r.searchable().contains(&q))
        .collect()
}

/// Find a row by id.
pub fn find<'a>(rows: &[&'a RowSpec], id: &str) -> Option<&'a RowSpec> {
    rows.iter().copied().find(|r| r.id == id)
}
