//! Editor dropdown, 3-page help modal, and slider widgets
//! (`EditorDropdown.java`, `EditorHelp.java`, `EditorSliderButton.java`).

use crate::game::spatial_gui::config::SpatialGuiConfig;
use crate::game::spatial_gui::lang;
use horizon_client::{
    hud::{HudAtlas, HudBatch, rgba},
    ui,
};

/// A horizontal slider control for numeric `SpatialGuiConfig` fields in the visual editor.
#[derive(Clone, Debug)]
pub struct EditorSlider {
    pub label_key: &'static str,
    pub min: f32,
    pub max: f32,
    pub value: f32,
    pub dragging: bool,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl EditorSlider {
    pub fn new(label_key: &'static str, min: f32, max: f32, value: f32) -> Self {
        Self {
            label_key,
            min,
            max,
            value: value.clamp(min, max),
            dragging: false,
            x: 0.0,
            y: 0.0,
            w: 140.0,
            h: 20.0,
        }
    }

    pub fn sync(&mut self, value: f32) {
        self.value = value.clamp(self.min, self.max);
    }

    pub fn contains(&self, mx: f32, my: f32) -> bool {
        mx >= self.x && mx < self.x + self.w && my >= self.y && my < self.y + self.h
    }

    pub fn set_from_cursor(&mut self, mx: f32) -> f32 {
        let t = ((mx - self.x - 4.0) / (self.w - 8.0).max(1.0)).clamp(0.0, 1.0);
        self.value = self.min + t * (self.max - self.min);
        self.value
    }

    pub fn draw(&self, batch: &mut HudBatch, atlas: &HudAtlas, mx: f32, my: f32, enabled: bool) {
        let hovered = enabled && self.contains(mx, my);
        let t = ((self.value - self.min) / (self.max - self.min).max(1e-4)).clamp(0.0, 1.0);
        let bg = if hovered || self.dragging {
            rgba(52, 58, 72, 225)
        } else {
            rgba(32, 36, 44, 210)
        };
        batch.fill(atlas, self.x, self.y, self.w, self.h, bg);
        batch.fill(atlas, self.x, self.y, self.w, 1.0, rgba(90, 100, 120, 200));
        batch.fill(
            atlas,
            self.x,
            self.y + self.h - 1.0,
            self.w,
            1.0,
            rgba(90, 100, 120, 200),
        );
        let knob_x = self.x + 2.0 + t * (self.w - 10.0);
        batch.fill(
            atlas,
            knob_x,
            self.y + 2.0,
            6.0,
            self.h - 4.0,
            if self.dragging {
                rgba(110, 195, 255, 255)
            } else {
                rgba(180, 195, 215, 230)
            },
        );
        let text = format!("{}: {:.2}", lang::tr(self.label_key), self.value);
        let tw = HudBatch::text_width(atlas, &text);
        let tx = self.x + ((self.w - tw) * 0.5).max(4.0);
        let ty = self.y + (self.h - 8.0) * 0.5;
        let col = if enabled { 0xFFFF_FFFF } else { 0xFF90_9090 };
        batch.text(atlas, &text, tx, ty, col, true);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HelpPage {
    Intro,
    Instructions,
    Profiles,
}

impl HelpPage {
    pub fn next(self) -> Self {
        match self {
            Self::Intro => Self::Instructions,
            Self::Instructions => Self::Profiles,
            Self::Profiles => Self::Intro,
        }
    }

    fn prefix_and_lines(self) -> (&'static str, usize, &'static str) {
        match self {
            Self::Intro => (
                "spatial-gui.editor.help.intro.",
                10,
                "spatial-gui.editor.help.show_intro",
            ),
            Self::Instructions => (
                "spatial-gui.editor.help.",
                14,
                "spatial-gui.editor.help.show_instructions",
            ),
            Self::Profiles => (
                "spatial-gui.editor.help.profile.",
                5,
                "spatial-gui.editor.help.show_profiles",
            ),
        }
    }
}

/// 3-page help modal inside the visual editor (`EditorHelp.java`).
#[derive(Clone, Debug)]
pub struct EditorHelp {
    pub open: bool,
    pub page: HelpPage,
}

impl Default for EditorHelp {
    fn default() -> Self {
        Self {
            open: false,
            page: HelpPage::Instructions,
        }
    }
}

impl EditorHelp {
    pub fn begin(&mut self, cfg: &mut SpatialGuiConfig, game_dir: &std::path::Path) {
        if !cfg.editor_intro_seen {
            self.open = true;
            self.page = HelpPage::Intro;
            cfg.editor_intro_seen = true;
            cfg.save(game_dir);
        } else {
            self.open = false;
            self.page = HelpPage::Instructions;
        }
    }

    pub fn draw(&self, batch: &mut HudBatch, atlas: &HudAtlas, mx: f32, my: f32) {
        if !self.open {
            return;
        }
        let panel_w = 320.0f32;
        let pad = 8.0f32;
        let line_h = 10.0f32;
        let title_h = 16.0f32;
        let (prefix, lines, _) = self.page.prefix_and_lines();
        let h = pad + title_h + lines as f32 * line_h + pad + 20.0 + pad;
        let x = ((batch.width - panel_w) * 0.5).round();
        let y = ((batch.height - h) * 0.5).max(8.0).round();

        batch.fill(
            atlas,
            0.0,
            0.0,
            batch.width,
            batch.height,
            rgba(0, 0, 0, 175),
        );
        batch.fill(
            atlas,
            x - 2.0,
            y - 2.0,
            panel_w + 4.0,
            h + 4.0,
            rgba(90, 180, 255, 255),
        );
        batch.fill(atlas, x, y, panel_w, h, rgba(16, 18, 24, 245));

        let mut ty = y + pad;
        let title = lang::tr(&format!("{prefix}title"));
        batch.text(atlas, &title, x + pad, ty, 0xFFFF_FFFF, true);
        ty += title_h;
        for i in 1..=lines {
            let line = lang::tr(&format!("{prefix}{i}"));
            batch.text(atlas, &line, x + pad, ty, 0xFFE0_E0E0, true);
            ty += line_h;
        }
        ty += pad;

        let btn_w = 100.0f32;
        let gap = 4.0f32;
        let bx = x + (panel_w - 2.0 * btn_w - gap) * 0.5;
        let (_, _, next_label) = self.page.next().prefix_and_lines();
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            bx,
            ty,
            btn_w,
            20.0,
            &lang::tr(next_label),
            true,
            mx >= bx && mx < bx + btn_w && my >= ty && my < ty + 20.0,
        );
        let cx = bx + btn_w + gap;
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            cx,
            ty,
            btn_w,
            20.0,
            &lang::tr("spatial-gui.editor.close"),
            true,
            mx >= cx && mx < cx + btn_w && my >= ty && my < ty + 20.0,
        );
    }

    /// Handles a left click while help is open; returns `true` if consumed.
    pub fn click(&mut self, gui_w: f32, gui_h: f32, mx: f32, my: f32) -> bool {
        if !self.open {
            return false;
        }
        let panel_w = 320.0f32;
        let pad = 8.0f32;
        let line_h = 10.0f32;
        let title_h = 16.0f32;
        let (_, lines, _) = self.page.prefix_and_lines();
        let h = pad + title_h + lines as f32 * line_h + pad + 20.0 + pad;
        let x = ((gui_w - panel_w) * 0.5).round();
        let y = ((gui_h - h) * 0.5).max(8.0).round();
        let ty = y + pad + title_h + lines as f32 * line_h + pad;
        let btn_w = 100.0f32;
        let gap = 4.0f32;
        let bx = x + (panel_w - 2.0 * btn_w - gap) * 0.5;
        let cx = bx + btn_w + gap;
        if mx >= bx && mx < bx + btn_w && my >= ty && my < ty + 20.0 {
            self.page = self.page.next();
            return true;
        }
        if mx >= cx && mx < cx + btn_w && my >= ty && my < ty + 20.0 {
            self.open = false;
            return true;
        }
        true
    }
}
