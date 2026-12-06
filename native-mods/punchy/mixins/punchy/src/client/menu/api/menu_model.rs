//! Port of `punchy.client.menu.api.MenuModel`: the built menu — the
//! tabs a provider produced.

use super::tab_spec::TabSpec;

/// The whole menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuModel {
    pub tabs: Vec<TabSpec>,
}

impl MenuModel {
    pub fn tab(&self, id: &str) -> Option<&TabSpec> {
        self.tabs.iter().find(|t| t.id == id)
    }

    /// Search every tab's rows (Java's global menu search): returns
    /// (tab id, row id) pairs whose row matches the query.
    pub fn search(&self, query: &str) -> Vec<(String, String)> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        for tab in &self.tabs {
            for row in tab.rows() {
                if row.searchable().contains(&q) {
                    out.push((tab.id.clone(), row.id.clone()));
                }
            }
        }
        out
    }
}
