//! Port of `punchy.client.menu.core.ui.ScrollPane`: a scrollable
//! region's model.

//! A scroll pane.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScrollPane {
    pub offset: i32,
    pub content_height: i32,
    pub view_height: i32,
}

impl ScrollPane {
    pub fn max_offset(&self) -> i32 {
        (self.content_height - self.view_height).max(0)
    }

    pub fn scroll_by(&mut self, amount: i32) {
        self.offset = (self.offset + amount).clamp(0, self.max_offset());
    }

    pub fn scroll_to(&mut self, y: i32) {
        self.offset = y.clamp(0, self.max_offset());
    }
}
