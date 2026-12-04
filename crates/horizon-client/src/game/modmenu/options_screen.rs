//! `ModMenuOptionsScreen`: full Rust port of
//! `com.terraformersmc.modmenu.gui.ModMenuOptionsScreen`.

use std::path::PathBuf;

use horizon_client::{
    hud::{HudAtlas, HudBatch},
    ui,
};
use winit::keyboard::KeyCode;

use super::config::{ModMenuConfig, save_and_update};
use super::draw::{draw_button, draw_scrollbar};
use super::lang::{tr, tr_or};
use super::layout::Rect;

pub struct ModMenuOptionsState {
    pub config: ModMenuConfig,
    pub scroll: f32,
    game_dir: PathBuf,
}

struct OptionRow {
    label: String,
    value: String,
}

impl ModMenuOptionsState {
    pub fn new(game_dir: PathBuf, config: ModMenuConfig) -> Self {
        Self {
            config,
            scroll: 0.0,
            game_dir,
        }
    }

    fn rows(&self) -> Vec<OptionRow> {
        let bool_val = |key: &str, v: bool| {
            tr(&format!(
                "option.modmenu.{key}.{}",
                if v { "true" } else { "false" }
            ))
        };
        let opt = |key: &str, value: String| OptionRow {
            label: tr(&format!("option.modmenu.{key}")),
            value,
        };
        vec![
            opt("sorting", tr(self.config.sorting.value_key())),
            opt(
                "count_libraries",
                bool_val("count_libraries", self.config.count_libraries),
            ),
            opt(
                "compact_list",
                bool_val("compact_list", self.config.compact_list),
            ),
            opt(
                "count_children",
                bool_val("count_children", self.config.count_children),
            ),
            opt(
                "mods_button_style",
                tr(self.config.mods_button_style.value_key()),
            ),
            opt(
                "game_menu_button_style",
                tr(self.config.game_menu_button_style.value_key()),
            ),
            opt(
                "count_hidden_mods",
                bool_val("count_hidden_mods", self.config.count_hidden_mods),
            ),
            opt(
                "mod_count_location",
                tr(self.config.mod_count_location.value_key()),
            ),
            opt(
                "hide_mod_links",
                bool_val("hide_mod_links", self.config.hide_mod_links),
            ),
            opt("show_libraries", tr(self.config.show_libraries.value_key())),
            opt(
                "hide_mod_license",
                bool_val("hide_mod_license", self.config.hide_mod_license),
            ),
            opt(
                "hide_badges",
                bool_val("hide_badges", self.config.hide_badges),
            ),
            opt(
                "hide_mod_credits",
                bool_val("hide_mod_credits", self.config.hide_mod_credits),
            ),
            opt(
                "easter_eggs",
                bool_val("easter_eggs", self.config.easter_eggs),
            ),
            opt(
                "random_java_colors",
                bool_val("random_java_colors", self.config.random_java_colors),
            ),
            opt(
                "translate_names",
                bool_val("translate_names", self.config.translate_names),
            ),
            opt(
                "translate_descriptions",
                bool_val("translate_descriptions", self.config.translate_descriptions),
            ),
            opt(
                "update_checker",
                bool_val("update_checker", self.config.update_checker),
            ),
            opt(
                "button_update_badge",
                bool_val("button_update_badge", self.config.button_update_badge),
            ),
            opt("update_channel", tr(self.config.update_channel.value_key())),
            opt(
                "quick_configure",
                bool_val("quick_configure", self.config.quick_configure),
            ),
        ]
    }

    fn cycle_option(&mut self, index: usize, step: i32) {
        let c = &mut self.config;
        match index {
            0 => c.sorting = c.sorting.cycle(step),
            1 => c.count_libraries = !c.count_libraries,
            2 => c.compact_list = !c.compact_list,
            3 => c.count_children = !c.count_children,
            4 => c.mods_button_style = c.mods_button_style.cycle(step),
            5 => c.game_menu_button_style = c.game_menu_button_style.cycle(step),
            6 => c.count_hidden_mods = !c.count_hidden_mods,
            7 => c.mod_count_location = c.mod_count_location.cycle(step),
            8 => c.hide_mod_links = !c.hide_mod_links,
            9 => c.show_libraries = c.show_libraries.cycle(step),
            10 => c.hide_mod_license = !c.hide_mod_license,
            11 => c.hide_badges = !c.hide_badges,
            12 => c.hide_mod_credits = !c.hide_mod_credits,
            13 => c.easter_eggs = !c.easter_eggs,
            14 => c.random_java_colors = !c.random_java_colors,
            15 => c.translate_names = !c.translate_names,
            16 => c.translate_descriptions = !c.translate_descriptions,
            17 => c.update_checker = !c.update_checker,
            18 => c.button_update_badge = !c.button_update_badge,
            19 => c.update_channel = c.update_channel.cycle(step),
            20 => c.quick_configure = !c.quick_configure,
            _ => {}
        }
        save_and_update(&self.game_dir, self.config.clone());
    }

    fn button_rects(w: f32, h: f32, count: usize, scroll: f32) -> (Rect, Vec<Rect>, Rect) {
        let list_r = Rect::new(0.0, 32.0, w, (h - 68.0).max(20.0));
        let col_w = 150.0;
        let gap = 10.0;
        let left_x = (w / 2.0).floor() - col_w - gap / 2.0;
        let right_x = (w / 2.0).floor() + gap / 2.0;
        let mut rects = Vec::with_capacity(count);
        for i in 0..count {
            let row = i / 2;
            let col = i % 2;
            let x = if col == 0 { left_x } else { right_x };
            let y = list_r.y + 8.0 + row as f32 * 25.0 - scroll;
            rects.push(Rect::new(x, y, col_w, 20.0));
        }
        let done = Rect::new((w / 2.0).floor() - 100.0, h - 28.0, 200.0, 20.0);
        (list_r, rects, done)
    }

    fn max_scroll(h: f32, count: usize) -> f32 {
        let rows = count.div_ceil(2);
        let content_h = 16.0 + rows as f32 * 25.0;
        let view_h = (h - 68.0).max(20.0);
        (content_h - view_h).max(0.0)
    }

    pub fn draw(&mut self, batch: &mut HudBatch, atlas: &HudAtlas, cursor: (f32, f32)) {
        let (w, h) = (batch.width, batch.height);
        ui::menu_background(batch, atlas, 0.0, 0.0, w, h, true);

        let title = tr("modmenu.options");
        let tw = HudBatch::text_width(atlas, &title);
        batch.text(
            atlas,
            &title,
            ((w - tw) / 2.0).floor(),
            12.0,
            0xFFFF_FFFF,
            true,
        );

        let rows = self.rows();
        let max_s = Self::max_scroll(h, rows.len());
        self.scroll = self.scroll.clamp(0.0, max_s);
        let (list_r, rects, done_r) = Self::button_rects(w, h, rows.len(), self.scroll);

        batch.fill(atlas, list_r.x, list_r.y, list_r.w, list_r.h, 0x4400_0000);
        let start = batch.vertices.len();
        for (row, r) in rows.iter().zip(&rects) {
            if r.y + r.h < list_r.y || r.y > list_r.y + list_r.h {
                continue;
            }
            let label = format!("{}: {}", row.label, row.value);
            draw_button(batch, atlas, *r, &label, cursor, true, false);
        }
        batch.clip_since(
            start,
            list_r.x,
            list_r.y,
            list_r.x + list_r.w,
            list_r.y + list_r.h,
        );
        draw_scrollbar(
            batch,
            atlas,
            w - 8.0,
            list_r.y,
            list_r.h,
            self.scroll,
            max_s,
        );

        draw_button(
            batch,
            atlas,
            done_r,
            &tr_or("gui.done", "Done"),
            cursor,
            true,
            false,
        );
    }

    /// Returns `true` when the options screen should close.
    pub fn mouse_down(
        &mut self,
        w: f32,
        h: f32,
        cursor: (f32, f32),
        button: i32,
        shift_held: bool,
    ) -> bool {
        if button != 0 {
            return false;
        }
        let p = [cursor.0, cursor.1];
        let rows = self.rows();
        let (list_r, rects, done_r) = Self::button_rects(w, h, rows.len(), self.scroll);
        if done_r.contains(p) {
            save_and_update(&self.game_dir, self.config.clone());
            return true;
        }
        if list_r.contains(p) {
            let step = if shift_held { -1 } else { 1 };
            for (i, r) in rects.iter().enumerate() {
                if r.contains(p) {
                    self.cycle_option(i, step);
                    return false;
                }
            }
        }
        false
    }

    pub fn scroll(&mut self, h: f32, wheel: f64) {
        let max_s = Self::max_scroll(h, self.rows().len());
        self.scroll = (self.scroll - wheel as f32 * 25.0).clamp(0.0, max_s);
    }

    pub fn key_pressed(&mut self, key: KeyCode) -> bool {
        if key == KeyCode::Escape {
            save_and_update(&self.game_dir, self.config.clone());
            return true;
        }
        false
    }
}
