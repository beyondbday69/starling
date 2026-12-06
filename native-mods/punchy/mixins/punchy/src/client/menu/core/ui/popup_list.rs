//! Port of `punchy.client.menu.core.ui.PopupList`: a popup list
//! (dropdown/picker) model.

//! A popup list.
#[derive(Clone, Debug, Default)]
pub struct PopupList {
    pub items: Vec<String>,
    pub highlighted: usize,
}

impl PopupList {
    pub fn highlight(&mut self, delta: i32) {
        if self.items.is_empty() {
            return;
        }
        let next = self.highlighted as i32 + delta;
        self.highlighted = next.clamp(0, self.items.len() as i32 - 1) as usize;
    }

    pub fn current(&self) -> Option<&str> {
        self.items.get(self.highlighted).map(String::as_str)
    }
}
