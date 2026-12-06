//! Port of `punchy.client.menu.core.ui.Dropdown`: a dropdown
//! selector's model.

//! A dropdown over string options.
#[derive(Clone, Debug, Default)]
pub struct Dropdown {
    pub options: Vec<String>,
    pub selected: usize,
    pub open: bool,
}

impl Dropdown {
    pub fn current(&self) -> Option<&str> {
        self.options.get(self.selected).map(String::as_str)
    }

    pub fn select(&mut self, index: usize) {
        if index < self.options.len() {
            self.selected = index;
            self.open = false;
        }
    }

    pub fn cycle(&mut self) {
        if !self.options.is_empty() {
            self.selected = (self.selected + 1) % self.options.len();
        }
    }
}
