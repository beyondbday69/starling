//! Port of `punchy.client.menu.core.Painter`: the painter handed to
//! widgets — a `Gfx` plus the theme and the current clip.

use super::gfx::Gfx;
use super::rect::Rect;
use super::theme::Theme;

/// Widget painting context.
pub struct Painter<'a> {
    pub gfx: &'a mut dyn Gfx,
    pub theme: Theme,
}

impl Painter<'_> {
    pub fn panel(&mut self, rect: Rect) {
        self.gfx.fill(rect, self.theme.panel);
        self.gfx.outline(rect, self.theme.border);
    }

    pub fn label(&mut self, x: i32, y: i32, text: &str) {
        self.gfx.text(x, y, text, self.theme.text, true);
    }

    pub fn dim_label(&mut self, x: i32, y: i32, text: &str) {
        self.gfx.text(x, y, text, self.theme.text_dim, true);
    }
}
