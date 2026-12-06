//! The menu's runtime state (the port's equivalent of the Java
//! menu screen's fields): the built model, the open tab, the search
//! query, the scroll offsets and the open/closed flag. Kept in
//! `core` with the rest of the menu machinery.

use crate::client::menu::api::menu_model::MenuModel;

/// The open menu's state.
#[derive(Clone, Debug, Default)]
pub struct MenuState {
    pub open: bool,
    pub model: Option<MenuModel>,
    pub tab_id: String,
    pub search: String,
    pub scroll: i32,
}

impl MenuState {
    /// A freshly opened menu (General tab, empty search).
    pub fn open() -> Self {
        Self {
            open: true,
            model: None,
            tab_id: "general".to_string(),
            search: String::new(),
            scroll: 0,
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.search.clear();
        self.scroll = 0;
    }

    pub fn select_tab(&mut self, tab_id: &str) {
        self.tab_id = tab_id.to_string();
        self.scroll = 0;
    }

    /// The rows visible under the current search (all rows of the
    /// current tab when the search is empty).
    pub fn visible_rows(&self) -> Vec<(String, String)> {
        let Some(model) = &self.model else {
            return Vec::new();
        };
        if !self.search.trim().is_empty() {
            return model.search(&self.search);
        }
        match model.tab(&self.tab_id) {
            Some(tab) => tab.rows().map(|r| (tab.id.clone(), r.id.clone())).collect(),
            None => Vec::new(),
        }
    }
}
