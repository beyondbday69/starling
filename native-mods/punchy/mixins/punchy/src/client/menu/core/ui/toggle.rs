//! Port of `punchy.client.menu.core.ui.Toggle`: the on/off switch
//! control.

use super::control::Control;
use crate::client::menu::core::input_event::InputEvent;
use crate::client::menu::core::mark_painter;
use crate::client::menu::core::painter::Painter;
use crate::client::menu::core::rect::Rect;

/// A toggle switch.
#[derive(Clone, Copy, Debug)]
pub struct Toggle {
    pub rect: Rect,
    pub value: bool,
}

impl Control for Toggle {
    fn rect(&self) -> Rect {
        self.rect
    }

    fn paint(&self, painter: &mut Painter) {
        let theme = painter.theme;
        painter.gfx.fill(self.rect, theme.panel_light);
        if self.value {
            mark_painter::check(painter.gfx, self.rect, theme.accent);
        } else {
            mark_painter::cross(painter.gfx, self.rect, theme.text_dim);
        }
    }

    fn input(&mut self, event: &InputEvent) -> bool {
        if let InputEvent::Click { x, y, .. } = event {
            if self.rect.contains(*x, *y) {
                self.value = !self.value;
                return true;
            }
        }
        false
    }
}
