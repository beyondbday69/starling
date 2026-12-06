//! Port of `punchy.client.menu.core.Layout`: vertical layout of a
//! page's rows inside a panel.

use super::metrics::Metrics;
use super::rect::Rect;

/// A vertical cursor over a panel's content area.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub area: Rect,
    pub y: i32,
}

impl Layout {
    pub fn new(area: Rect) -> Self {
        Self {
            area,
            y: area.y + Metrics::PANEL_PADDING,
        }
    }

    /// The next row's rect, advancing the cursor.
    pub fn row(&mut self, height: i32) -> Rect {
        let rect = Rect::new(
            self.area.x + Metrics::PANEL_PADDING,
            self.y,
            self.area.w - Metrics::PANEL_PADDING * 2,
            height,
        );
        self.y += height + Metrics::ROW_GAP;
        rect
    }

    pub fn gap(&mut self, height: i32) {
        self.y += height;
    }

    pub fn remaining(&self) -> i32 {
        (self.area.bottom() - Metrics::PANEL_PADDING - self.y).max(0)
    }
}
