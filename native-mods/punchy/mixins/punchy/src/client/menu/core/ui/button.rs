//! Port of `punchy.client.menu.core.ui.Button`: a labelled button.

use super::control::Control;
use crate::client::menu::api::text::Text;
use crate::client::menu::core::input_event::InputEvent;
use crate::client::menu::core::painter::Painter;
use crate::client::menu::core::rect::Rect;

/// A button.
#[derive(Clone, Debug)]
pub struct Button {
    pub rect: Rect,
    pub label: Text,
    pub pressed: bool,
}

impl Button {
    pub fn new(rect: Rect, label: Text) -> Self {
        Self {
            rect,
            label,
            pressed: false,
        }
    }
}

impl Control for Button {
    fn rect(&self) -> Rect {
        self.rect
    }

    fn paint(&self, painter: &mut Painter) {
        painter.panel(self.rect);
        painter.label(self.rect.x + 6, self.rect.y + 6, &self.label.fallback);
    }

    fn input(&mut self, event: &InputEvent) -> bool {
        if let InputEvent::Click { x, y, .. } = event {
            if self.rect.contains(*x, *y) {
                self.pressed = true;
                return true;
            }
        }
        false
    }
}
