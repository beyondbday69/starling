//! Port of `punchy.client.menu.core.ui.Chip`: a small pill label.

use crate::client::menu::api::text::Text;
use crate::client::menu::core::painter::Painter;
use crate::client::menu::core::rect::Rect;

/// A chip.
#[derive(Clone, Debug)]
pub struct Chip {
    pub rect: Rect,
    pub label: Text,
    pub active: bool,
}

impl Chip {
    pub fn paint(&self, painter: &mut Painter) {
        let theme = painter.theme;
        painter.gfx.fill(
            self.rect,
            if self.active {
                theme.accent
            } else {
                theme.panel_light
            },
        );
        painter.label(self.rect.x + 4, self.rect.y + 3, &self.label.fallback);
    }
}
