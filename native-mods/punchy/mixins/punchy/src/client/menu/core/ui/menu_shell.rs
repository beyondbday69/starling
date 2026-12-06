//! Port of `punchy.client.menu.core.ui.MenuShell`: the menu
//! shell's layout — tab list on the left, page on the right, search
//! on top.

use crate::client::menu::core::metrics::Metrics;
use crate::client::menu::core::rect::Rect;

/// The shell's regions for a window size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShellLayout {
    pub panel: Rect,
    pub tabs: Rect,
    pub search: Rect,
    pub page: Rect,
}

/// Compute the shell layout for a window.
pub fn layout(window_w: i32, window_h: i32) -> ShellLayout {
    let panel = Rect::new(10, 10, (window_w - 20).max(0), (window_h - 20).max(0));
    let tabs = Rect::new(panel.x, panel.y, Metrics::TAB_WIDTH, panel.h);
    let search = Rect::new(
        panel.x + Metrics::TAB_WIDTH,
        panel.y,
        panel.w - Metrics::TAB_WIDTH,
        24,
    );
    let page = Rect::new(
        panel.x + Metrics::TAB_WIDTH,
        panel.y + 24,
        panel.w - Metrics::TAB_WIDTH,
        (panel.h - 24).max(0),
    );
    ShellLayout {
        panel,
        tabs,
        search,
        page,
    }
}
