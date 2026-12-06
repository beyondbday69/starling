//! Port of `punchy.client.menu.core.ui.Widget`: the base widget
//! shape — a rect plus focus/visibility state.

use crate::client::menu::core::rect::Rect;

/// A widget's shared state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Widget {
    pub rect: Rect,
    pub focused: bool,
    pub visible: bool,
}

impl Widget {
    pub fn new(rect: Rect) -> Self {
        Self {
            rect,
            focused: false,
            visible: true,
        }
    }
}
