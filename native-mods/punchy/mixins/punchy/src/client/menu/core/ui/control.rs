//! Port of `punchy.client.menu.core.ui.Control`: a widget that
//! edits a value — the trait the rows' controls implement.

use crate::client::menu::core::input_event::InputEvent;
use crate::client::menu::core::painter::Painter;
use crate::client::menu::core::rect::Rect;

/// An editable control.
pub trait Control {
    fn rect(&self) -> Rect;
    fn paint(&self, painter: &mut Painter);
    /// Handle input; true when the value changed.
    fn input(&mut self, event: &InputEvent) -> bool;
}
