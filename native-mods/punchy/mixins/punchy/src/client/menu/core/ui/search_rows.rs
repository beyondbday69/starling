//! Port of `punchy.client.menu.core.ui.SearchRows`: the search
//! results page's rows — matches across all tabs, grouped by tab.

use crate::client::menu::api::menu_model::MenuModel;

/// Search result rows as (tab id, row id) in model order.
pub fn results(model: &MenuModel, query: &str) -> Vec<(String, String)> {
    model.search(query)
}
