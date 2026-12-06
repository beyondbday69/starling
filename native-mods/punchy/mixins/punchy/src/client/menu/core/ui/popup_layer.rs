//! Port of `punchy.client.menu.core.ui.PopupLayer`: the popup
//! stack over a page.

//! The popup stack (bottom → top).
#[derive(Clone, Debug, Default)]
pub struct PopupLayer {
    pub stack: Vec<String>,
}

impl PopupLayer {
    pub fn push(&mut self, id: &str) {
        self.stack.push(id.to_string());
    }

    pub fn pop(&mut self) -> Option<String> {
        self.stack.pop()
    }

    pub fn top(&self) -> Option<&str> {
        self.stack.last().map(String::as_str)
    }

    pub fn close_all(&mut self) {
        self.stack.clear();
    }
}
