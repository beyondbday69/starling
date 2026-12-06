//! Port of `punchy.client.menu.core.ui.SearchIndex`: the search
//! index over a built menu model.

use crate::client::menu::api::menu_model::MenuModel;

/// An index of (tab, row) by lowercase search text.
#[derive(Clone, Debug, Default)]
pub struct SearchIndex {
    entries: Vec<(String, String, String)>,
}

impl SearchIndex {
    pub fn build(model: &MenuModel) -> Self {
        let mut entries = Vec::new();
        for tab in &model.tabs {
            for row in tab.rows() {
                entries.push((tab.id.clone(), row.id.clone(), row.searchable()));
            }
        }
        Self { entries }
    }

    pub fn query(&self, query: &str) -> Vec<(String, String)> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        self.entries
            .iter()
            .filter(|(_, _, text)| text.contains(&q))
            .map(|(tab, row, _)| (tab.clone(), row.clone()))
            .collect()
    }
}
