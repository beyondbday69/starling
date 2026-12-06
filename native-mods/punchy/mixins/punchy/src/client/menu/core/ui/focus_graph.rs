//! Port of `punchy.client.menu.core.ui.FocusGraph`: keyboard focus
//! order over widget ids.

//! A focus order.
#[derive(Clone, Debug, Default)]
pub struct FocusGraph {
    pub order: Vec<String>,
    pub current: usize,
}

impl FocusGraph {
    pub fn next(&mut self) -> Option<&str> {
        if self.order.is_empty() {
            return None;
        }
        self.current = (self.current + 1) % self.order.len();
        self.order.get(self.current).map(String::as_str)
    }

    pub fn previous(&mut self) -> Option<&str> {
        if self.order.is_empty() {
            return None;
        }
        self.current = (self.current + self.order.len() - 1) % self.order.len();
        self.order.get(self.current).map(String::as_str)
    }
}
