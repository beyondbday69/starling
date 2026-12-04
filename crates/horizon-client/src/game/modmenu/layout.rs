//! Screen geometry for `ModsScreen`, `ModListWidget`, and `DescriptionListWidget`.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, p: [f32; 2]) -> bool {
        p[0] >= self.x && p[0] < self.x + self.w && p[1] >= self.y && p[1] < self.y + self.h
    }
}

pub const RIGHT_PANE_Y: f32 = 48.0;
pub const ROW_HEIGHT: f32 = 36.0;
pub const ROW_HEIGHT_COMPACT: f32 = 23.0;
pub const ICON_SIZE: f32 = 32.0;
pub const ICON_SIZE_COMPACT: f32 = 19.0;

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
            ROW_HEIGHT_COMPACT
        } else {
            ROW_HEIGHT
        }
    }

    pub fn icon_size(&self) -> f32 {
        if self.compact {
            ICON_SIZE_COMPACT
        } else {
            ICON_SIZE
        }
    }

    pub fn pane_y(&self) -> f32 {
        if self.config_mode { 48.0 } else { 67.0 }
    }

    pub fn list(&self) -> Rect {
        let y = self.pane_y();
        Rect::new(
            0.0,
            y,
            self.pane_width(),
            (self.window[1] - y - 36.0).max(0.0),
        )
    }

    pub fn search_box(&self) -> Rect {
        let filters = if self.config_mode { 0.0 } else { 22.0 };
        let max = (self.pane_width() - 32.0 - filters).max(40.0);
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
        Rect::new(s.x + s.w + 2.0, 22.0, 20.0, 20.0)
    }

    pub fn filter_buttons(
        &self,
        sorting_text: f32,
        libraries_text: f32,
        filters_x: f32,
    ) -> [Rect; 2] {
        let sorting_w = sorting_text + 24.0;
        let libraries_w = libraries_text + 16.0;
        [
            Rect::new(filters_x, 45.0, sorting_w, 20.0),
            Rect::new(filters_x + sorting_w + 2.0, 45.0, libraries_w, 20.0),
        ]
    }

    pub fn configure_button(&self) -> Rect {
        Rect::new(self.window[0] - 24.0, RIGHT_PANE_Y, 20.0, 20.0)
    }

    pub fn link_buttons(&self) -> [Rect; 2] {
        let each = (self.pane_width() / 2.0).floor() - 2.0;
        let w = each.min(200.0).max(20.0);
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

    pub fn description(&self) -> Rect {
        let y = RIGHT_PANE_Y + 60.0;
        Rect::new(
            self.right_pane_x(),
            y,
            self.pane_width(),
            (self.window[1] - RIGHT_PANE_Y - 96.0).max(0.0),
        )
    }

    pub fn mods_folder_button(&self) -> Rect {
        let bw = 110.0;
        Rect::new(
            (self.window[0] / 2.0).floor() - 166.0,
            self.window[1] - 28.0,
            bw,
            20.0,
        )
    }

    pub fn options_button(&self) -> Rect {
        let bw = 110.0;
        Rect::new(
            (self.window[0] / 2.0).floor() - 52.0,
            self.window[1] - 28.0,
            bw,
            20.0,
        )
    }

    pub fn done_button(&self) -> Rect {
        let bw = 104.0;
        Rect::new(
            (self.window[0] / 2.0).floor() + 62.0,
            self.window[1] - 28.0,
            bw,
            20.0,
        )
    }

    pub fn max_list_scroll(&self, rows: usize) -> f32 {
        (rows as f32 * self.row_height() - self.list().h).max(0.0)
    }

    pub fn row_at(&self, p: [f32; 2], scroll: f32, rows: usize) -> Option<usize> {
        let list = self.list();
        if !list.contains(p) {
            return None;
        }
        let i = ((p[1] - list.y + scroll) / self.row_height()).floor();
        (i >= 0.0 && (i as usize) < rows).then_some(i as usize)
    }

    pub fn reveal_row(&self, scroll: f32, i: usize) -> f32 {
        let top = i as f32 * self.row_height();
        let bottom = top + self.row_height();
        let h = self.list().h;
        if top < scroll {
            top
        } else if bottom > scroll + h {
            bottom - h
        } else {
            scroll
        }
    }
}
