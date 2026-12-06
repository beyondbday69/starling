//! Port of `punchy.client.menu.core.ui.Page`: one page's widget
//! state — its rows' controls and scroll offset.

//! A page's state.
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub tab_id: String,
    pub scroll: i32,
    pub focused_row: Option<String>,
}

impl Page {
    pub fn scroll_by(&mut self, amount: i32, max: i32) {
        self.scroll = (self.scroll + amount).clamp(0, max.max(0));
    }
}
