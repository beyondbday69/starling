//! `ModsScreen.java`, `ModListWidget.java` and `ModListEntry.java`: where everything sits.
//! All numbers are GUI pixels.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }

    pub fn contains(&self, p: [f32; 2]) -> bool {
        p[0] >= self.x && p[0] < self.x + self.w && p[1] >= self.y && p[1] < self.y + self.h
    }
}

const RIGHT_PANE_Y: f32 = 48.0;
/// A row of the list (`ModMenuConfig.COMPACT_LIST`).
pub const ROW: f32 = 36.0;
pub const ROW_COMPACT: f32 = 23.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub window: [f32; 2],
    pub config_mode: bool,
    pub compact: bool,
}

impl Layout {
    pub fn pane_width(&self) -> f32 {
        (self.window[0] / 2.0).floor() - 8.0
    }

    pub fn right_pane_x(&self) -> f32 {
        self.window[0] - self.pane_width()
    }

    pub fn row_height(&self) -> f32 {
        if self.compact {
            ROW_COMPACT
        } else {
            ROW
        }
    }

    fn pane_y(&self) -> f32 {
        if self.config_mode {
            48.0
        } else {
            48.0 + 19.0
        }
    }

    /// The list's box.
    pub fn list(&self) -> Rect {
        let y = self.pane_y();
        Rect::new(0.0, y, self.pane_width(), self.window[1] - y - 36.0)
    }

    pub fn search_box(&self) -> Rect {
        let filters = if self.config_mode { 0.0 } else { 22.0 };
        let max = self.pane_width() - 32.0 - filters;
        let w = if self.config_mode {
            max.min(200.0)
        } else {
            max
        };
        let x = (self.pane_width() / 2.0).floor() - (w / 2.0).floor() - (filters / 2.0).floor();
        Rect::new(x, 22.0, w, 20.0)
    }

    pub fn filters_button(&self) -> Rect {
        let s = self.search_box();
        Rect::new(
            (self.pane_width() / 2.0).floor() + (s.w / 2.0).floor() - 10.0 + 2.0,
            22.0,
            20.0,
            20.0,
        )
    }

    /// Sort and library buttons, side by side below the search box (`y` 45), given the width
    /// of each label.
    pub fn filter_buttons(&self, sorting_text: f32, libraries_text: f32) -> [Rect; 2] {
        let sorting_w = sorting_text + 28.0;
        let libraries_w = libraries_text + 20.0;
        let total = libraries_w + sorting_w + 2.0;
        let x = ((self.pane_width() - total) / 2.0).floor().max(0.0);
        [
            Rect::new(x, 45.0, sorting_w, 20.0),
            Rect::new(x + sorting_w + 2.0, 45.0, libraries_w, 20.0),
        ]
    }

    pub fn configure_button(&self) -> Rect {
        Rect::new(self.window[0] - 24.0, RIGHT_PANE_Y, 20.0, 20.0)
    }

    /// Website and issues buttons.
    pub fn link_buttons(&self) -> [Rect; 2] {
        let each = (self.pane_width() / 2.0).floor() - 2.0;
        let w = each.min(200.0);
        let x = self.right_pane_x();
        [
            Rect::new(
                x + (each / 2.0).floor() - (w / 2.0).floor(),
                RIGHT_PANE_Y + 36.0,
                w,
                20.0,
            ),
            Rect::new(
                x + each + 4.0 + (each / 2.0).floor() - (w / 2.0).floor(),
                RIGHT_PANE_Y + 36.0,
                w,
                20.0,
            ),
        ]
    }

    /// The description box on the right.
    pub fn description(&self) -> Rect {
        let y = RIGHT_PANE_Y + 60.0;
        Rect::new(
            self.right_pane_x(),
            y,
            self.pane_width(),
            self.window[1] - RIGHT_PANE_Y - 96.0,
        )
    }

    pub fn done_button(&self) -> Rect {
        let w = 200.0;
        Rect::new(
            (self.window[0] / 2.0).floor() - 100.0,
            self.window[1] - 28.0,
            w,
            20.0,
        )
    }

    pub fn rows_visible(&self) -> usize {
        (self.list().h / self.row_height()).floor().max(0.0) as usize
    }

    pub fn max_scroll(&self, rows: usize) -> f32 {
        (rows as f32 * self.row_height() - self.list().h).max(0.0)
    }

    /// The row under `p`, given the scroll offset in pixels and the row count.
    pub fn row_at(&self, p: [f32; 2], scroll: f32, rows: usize) -> Option<usize> {
        let list = self.list();
        if !list.contains(p) {
            return None;
        }
        let i = ((p[1] - list.y + scroll) / self.row_height()).floor();
        (i >= 0.0 && (i as usize) < rows).then_some(i as usize)
    }

    /// The top of row `i` on the screen.
    pub fn row_y(&self, i: usize, scroll: f32) -> f32 {
        self.list().y + i as f32 * self.row_height() - scroll
    }
}

/// A scroll of `wheel` notches (up is positive): 2 rows a notch, kept inside the list.
pub fn scrolled(layout: &Layout, scroll: f32, wheel: f32, rows: usize) -> f32 {
    (scroll - wheel * layout.row_height() * 2.0).clamp(0.0, layout.max_scroll(rows))
}

/// Keeps row `i` in view.
pub fn reveal(layout: &Layout, scroll: f32, i: usize) -> f32 {
    let top = i as f32 * layout.row_height();
    let bottom = top + layout.row_height();
    let h = layout.list().h;
    if top < scroll {
        top
    } else if bottom > scroll + h {
        bottom - h
    } else {
        scroll
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l() -> Layout {
        Layout {
            window: [427.0, 240.0],
            config_mode: false,
            compact: false,
        }
    }

    #[test]
    fn the_panes_split_the_window() {
        let l = l();
        assert_eq!(l.pane_width(), 205.0); // 427 / 2 = 213, less 8
        assert_eq!(l.right_pane_x(), 222.0);
        assert_eq!(l.list(), Rect::new(0.0, 67.0, 205.0, 137.0));
    }

    #[test]
    fn config_mode_gives_the_list_more_room() {
        let l = Layout {
            config_mode: true,
            ..l()
        };
        assert_eq!(l.list().y, 48.0);
        assert_eq!(l.search_box().w, 173.0); // 205 - 32
    }

    #[test]
    fn rows_are_found_under_the_pointer() {
        let l = l();
        assert_eq!(l.row_at([10.0, 67.0], 0.0, 5), Some(0));
        assert_eq!(l.row_at([10.0, 67.0 + 36.0], 0.0, 5), Some(1));
        assert_eq!(l.row_at([10.0, 67.0], 36.0, 5), Some(1)); // scrolled one row
        assert_eq!(l.row_at([10.0, 10.0], 0.0, 5), None); // above the list
        assert_eq!(l.row_at([300.0, 100.0], 0.0, 5), None); // right pane
        assert_eq!(l.row_at([10.0, 67.0 + 36.0 * 3.0], 0.0, 3), None); // past the rows
    }

    #[test]
    fn scrolling_stays_inside_the_list() {
        let l = l();
        // 10 rows of 36 = 360, the list is 137 high: 223 to scroll.
        assert_eq!(l.max_scroll(10), 223.0);
        assert_eq!(scrolled(&l, 0.0, 1.0, 10), 0.0); // up at the top
        assert_eq!(scrolled(&l, 0.0, -1.0, 10), 72.0);
        assert_eq!(scrolled(&l, 200.0, -1.0, 10), 223.0);
        assert_eq!(l.max_scroll(2), 0.0); // fits
    }

    #[test]
    fn revealing_a_row_scrolls_just_enough() {
        let l = l();
        assert_eq!(reveal(&l, 0.0, 1), 0.0); // already in view
        assert_eq!(reveal(&l, 0.0, 5), 5.0 * 36.0 + 36.0 - 137.0);
        assert_eq!(reveal(&l, 200.0, 2), 72.0);
    }

    #[test]
    fn compact_rows_are_shorter() {
        let l = Layout {
            compact: true,
            ..l()
        };
        assert_eq!(l.row_height(), 23.0);
        assert_eq!(l.rows_visible(), 5); // 137 / 23
    }

    #[test]
    fn link_buttons_sit_side_by_side() {
        let [a, b] = l().link_buttons();
        assert!(a.x + a.w < b.x);
        assert_eq!(a.y, 84.0);
    }
}
