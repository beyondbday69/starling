//! Port of `punchy.client.menu.core.ui.ItemGrid`: a grid of items
//! (the blacklist/custom pages' picker).

//! An item grid's model.
#[derive(Clone, Debug, Default)]
pub struct ItemGrid {
    pub items: Vec<String>,
    pub columns: usize,
    pub selected: Option<usize>,
}

impl ItemGrid {
    pub fn rows(&self) -> usize {
        if self.columns == 0 {
            return 0;
        }
        self.items.len().div_ceil(self.columns)
    }

    pub fn at(&self, row: usize, col: usize) -> Option<&str> {
        self.items.get(row * self.columns + col).map(String::as_str)
    }
}
