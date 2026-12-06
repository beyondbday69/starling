//! Port of `punchy.client.menu.core.ui.Ui`: the UI facade — the
//! entry points widgets share (theme access and the standard row
//! height).

use crate::client::menu::core::metrics::Metrics;
use crate::client::menu::core::theme::Theme;

/// The current theme (the menu builds one per open).
pub fn theme() -> Theme {
    Theme::default()
}

/// The standard row height.
pub fn row_height() -> i32 {
    Metrics::ROW_HEIGHT
}
