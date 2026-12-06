//! Port of `punchy.client.menu.core.ui.TabList`: the tab list
//! widget's model.

//! The tab list.
#[derive(Clone, Debug, Default)]
pub struct TabList {
    pub tab_ids: Vec<String>,
    pub selected: usize,
}

impl TabList {
    pub fn select(&mut self, id: &str) -> bool {
        match self.tab_ids.iter().position(|t| t == id) {
            Some(i) => {
                self.selected = i;
                true
            }
            None => false,
        }
    }

    pub fn current(&self) -> Option<&str> {
        self.tab_ids.get(self.selected).map(String::as_str)
    }
}
