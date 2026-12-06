//! Port of `punchy.client.menu.core.ui.Tooltip`: a tooltip's
//! model — the text and its anchor.

use crate::client::menu::api::text::Text;
use crate::client::menu::core::rect::Rect;

/// A tooltip.
#[derive(Clone, Debug)]
pub struct Tooltip {
    pub text: Text,
    pub anchor: Rect,
}
