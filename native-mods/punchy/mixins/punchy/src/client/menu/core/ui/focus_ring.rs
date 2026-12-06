//! Port of `punchy.client.menu.core.ui.FocusRing`: draws the focus
//! outline around a rect.

use crate::client::menu::core::gfx::Gfx;
use crate::client::menu::core::rect::Rect;
use crate::client::menu::core::theme::Theme;

/// Draw the focus ring.
pub fn draw(gfx: &mut dyn Gfx, rect: Rect, theme: &Theme) {
    gfx.outline(rect.inset(-1), theme.accent);
}
