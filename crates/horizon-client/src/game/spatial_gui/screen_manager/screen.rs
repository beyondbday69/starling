//! 3-column Screen Manager UI (`ScreenManagerScreen.java` + `ScreenManagerDropdown.java`
//! + `ScreenManagerHelp.java`).

use super::data::{ScreenColumn, ScreenManagerData, SortOrder};
use crate::game::spatial_gui::config::SpatialGuiConfig;
use crate::game::spatial_gui::editor::EditorProfiles;
use crate::game::spatial_gui::lang;
use crate::game::spatial_gui::profiles::ConfigManager;
use horizon_client::{
    hud::{HudAtlas, HudBatch, rgba},
    ui,
};
use std::path::Path;
use winit::keyboard::KeyCode;

const MARGIN: f32 = 8.0;
const BTN_H: f32 = 20.0;

#[derive(Clone, Debug, Default)]
pub struct ScreenManagerScreen {
    pub data: ScreenManagerData,
    pub dropdown_open: bool,
    pub help_open: bool,
    pub help_page: usize,
    pub gui_width: f32,
    pub gui_height: f32,
}

impl ScreenManagerScreen {
    pub fn draw(
        &mut self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cfg: &SpatialGuiConfig,
        mgr: &ConfigManager,
        mx: f32,
        my: f32,
    ) {
        self.gui_width = batch.width;
        self.gui_height = batch.height;
        let gw = batch.width;
        let gh = batch.height;

        batch.fill(atlas, 0.0, 0.0, gw, gh, rgba(14, 16, 22, 220));

        // Title + search box
        let title = lang::tr("spatial-gui.screen_manager.title");
        batch.text(atlas, &title, MARGIN, MARGIN + 4.0, 0xFFFF_FFFF, true);

        let search_x = MARGIN + 130.0;
        let search_w = (gw - search_x - 190.0).max(90.0);
        batch.fill(
            atlas,
            search_x,
            MARGIN,
            search_w,
            BTN_H,
            rgba(24, 28, 36, 240),
        );
        batch.fill(
            atlas,
            search_x,
            MARGIN + BTN_H - 1.0,
            search_w,
            1.0,
            rgba(90, 140, 210, 200),
        );
        let search_text = if self.data.search.is_empty() {
            lang::tr("spatial-gui.screen_manager.search")
        } else {
            self.data.search.clone()
        };
        let search_col = if self.data.search.is_empty() {
            0xFF88_92A0
        } else {
            0xFFFF_FFFF
        };
        batch.text(
            atlas,
            &search_text,
            search_x + 6.0,
            MARGIN + 6.0,
            search_col,
            true,
        );

        // Sort + Advanced + Help buttons
        let sort_x = search_x + search_w + 6.0;
        let sort_lbl = match self.data.sort {
            SortOrder::Alphabetical => "A-Z",
            SortOrder::Reverse => "Z-A",
        };
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            sort_x,
            MARGIN,
            34.0,
            BTN_H,
            sort_lbl,
            true,
            in_rect(mx, my, sort_x, MARGIN, 34.0, BTN_H),
        );

        let adv_x = sort_x + 38.0;
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            adv_x,
            MARGIN,
            84.0,
            BTN_H,
            &lang::tr(if self.data.advanced_mode {
                "spatial-gui.screen_manager.advanced_on"
            } else {
                "spatial-gui.screen_manager.advanced_off"
            }),
            true,
            in_rect(mx, my, adv_x, MARGIN, 84.0, BTN_H),
        );

        let help_x = gw - MARGIN - 20.0;
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            help_x,
            MARGIN,
            20.0,
            BTN_H,
            "?",
            true,
            in_rect(mx, my, help_x, MARGIN, 20.0, BTN_H),
        );

        // 3 columns: Unsorted, Enabled, Disabled
        let col_top = MARGIN + BTN_H + 10.0;
        let col_bot = gh - MARGIN - BTN_H - 8.0;
        let col_h = (col_bot - col_top).max(40.0);
        let col_gap = 8.0;
        let col_w = ((gw - MARGIN * 2.0 - col_gap * 2.0) / 3.0).max(60.0);

        let cols = [
            (
                ScreenColumn::Unsorted,
                "spatial-gui.screen_manager.unsorted",
                0xFFB0_B8C4,
            ),
            (
                ScreenColumn::Enabled,
                "spatial-gui.screen_manager.enabled",
                0xFF70_E088,
            ),
            (
                ScreenColumn::Disabled,
                "spatial-gui.screen_manager.disabled",
                0xFFF0_7878,
            ),
        ];

        for (idx, (col, title_key, hdr_col)) in cols.iter().enumerate() {
            let cx = MARGIN + idx as f32 * (col_w + col_gap);
            batch.fill(atlas, cx, col_top, col_w, col_h, rgba(22, 25, 32, 210));
            batch.fill(atlas, cx, col_top, col_w, 16.0, rgba(34, 40, 52, 230));
            batch.text(
                atlas,
                &lang::tr(title_key),
                cx + 6.0,
                col_top + 4.0,
                *hdr_col,
                true,
            );

            let items = self.data.column_items(cfg, *col);
            let mut ry = col_top + 18.0;
            for id in items {
                if ry + 14.0 > col_top + col_h {
                    break;
                }
                let selected = self.data.selected_id.as_deref() == Some(id.as_str());
                let hovered = in_rect(mx, my, cx + 2.0, ry, col_w - 4.0, 13.0);
                if selected {
                    batch.fill(
                        atlas,
                        cx + 2.0,
                        ry,
                        col_w - 4.0,
                        13.0,
                        rgba(60, 115, 195, 160),
                    );
                } else if hovered {
                    batch.fill(
                        atlas,
                        cx + 2.0,
                        ry,
                        col_w - 4.0,
                        13.0,
                        rgba(255, 255, 255, 24),
                    );
                }
                let lbl = self.data.display_label(&id);
                batch.text(atlas, &lbl, cx + 6.0, ry + 2.5, 0xFFE8_ECF2, true);
                ry += 14.0;
            }
        }

        // Bottom bar: Done button + Profile Dropdown for selected screen
        let bot_y = gh - MARGIN - BTN_H;
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            MARGIN,
            bot_y,
            80.0,
            BTN_H,
            &lang::tr("spatial-gui.screen_manager.done"),
            true,
            in_rect(mx, my, MARGIN, bot_y, 80.0, BTN_H),
        );

        if let Some(ref sel) = self.data.selected_id {
            // Move buttons for selected item
            let mut mbx = MARGIN + 88.0;
            for (col, key) in [
                (
                    ScreenColumn::Unsorted,
                    "spatial-gui.screen_manager.unsorted",
                ),
                (ScreenColumn::Enabled, "spatial-gui.screen_manager.enabled"),
                (
                    ScreenColumn::Disabled,
                    "spatial-gui.screen_manager.disabled",
                ),
            ] {
                let bw = 66.0;
                crate::game::spatial_gui::util::draw_button(
                    batch,
                    atlas,
                    mbx,
                    bot_y,
                    bw,
                    BTN_H,
                    &lang::tr(key),
                    true,
                    in_rect(mx, my, mbx, bot_y, bw, BTN_H),
                );
                let _ = col;
                mbx += bw + 4.0;
            }

            let dd_w = 140.0;
            let dd_x = gw - MARGIN - dd_w;
            let cur_slot = mgr
                .profiles
                .get_screen_profile(sel)
                .and_then(|n| mgr.profiles.names().iter().position(|p| p == n))
                .unwrap_or_else(|| EditorProfiles::default_slot(mgr));
            let hdr = format!(
                "({}) {} {}",
                cur_slot + 1,
                EditorProfiles::label(mgr, cur_slot),
                if self.dropdown_open { "▼" } else { "▲" }
            );
            crate::game::spatial_gui::util::draw_button(
                batch,
                atlas,
                dd_x,
                bot_y,
                dd_w,
                BTN_H,
                &hdr,
                true,
                in_rect(mx, my, dd_x, bot_y, dd_w, BTN_H),
            );
            if self.dropdown_open {
                let count = EditorProfiles::count(mgr);
                let top_y = bot_y - count as f32 * BTN_H;
                for i in 0..count {
                    let ry = top_y + i as f32 * BTN_H;
                    let lbl = format!("({}) {}", i + 1, EditorProfiles::label(mgr, i));
                    crate::game::spatial_gui::util::draw_button(
                        batch,
                        atlas,
                        dd_x,
                        ry,
                        dd_w,
                        BTN_H,
                        &lbl,
                        i != cur_slot,
                        in_rect(mx, my, dd_x, ry, dd_w, BTN_H),
                    );
                }
            }
        }

        if self.help_open {
            self.draw_help(batch, atlas, mx, my);
        }
    }

    fn draw_help(&self, batch: &mut HudBatch, atlas: &HudAtlas, mx: f32, my: f32) {
        let panel_w = 320.0;
        let pad = 8.0;
        let (prefix, lines, switch_key) = if self.help_page == 0 {
            (
                "spatial-gui.screen_manager.help.basics.",
                8usize,
                "spatial-gui.screen_manager.help.show_shortcuts",
            )
        } else {
            (
                "spatial-gui.screen_manager.help.shortcuts.",
                6usize,
                "spatial-gui.screen_manager.help.show_basics",
            )
        };
        let h = pad + 16.0 + lines as f32 * 10.0 + pad + BTN_H + pad;
        let x = ((self.gui_width - panel_w) * 0.5).round();
        let y = ((self.gui_height - h) * 0.5).max(8.0).round();

        batch.fill(
            atlas,
            0.0,
            0.0,
            self.gui_width,
            self.gui_height,
            rgba(0, 0, 0, 178),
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
        batch.text(
            atlas,
            &lang::tr(&format!("{prefix}title")),
            x + pad,
            ty,
            0xFFFF_FFFF,
            true,
        );
        ty += 16.0;
        for i in 1..=lines {
            batch.text(
                atlas,
                &lang::tr(&format!("{prefix}{i}")),
                x + pad,
                ty,
                0xFFE0_E0E0,
                true,
            );
            ty += 10.0;
        }
        ty += pad;

        let bx = x + (panel_w - 204.0) * 0.5;
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            bx,
            ty,
            100.0,
            BTN_H,
            &lang::tr(switch_key),
            true,
            in_rect(mx, my, bx, ty, 100.0, BTN_H),
        );
        crate::game::spatial_gui::util::draw_button(
            batch,
            atlas,
            bx + 104.0,
            ty,
            100.0,
            BTN_H,
            &lang::tr("spatial-gui.screen_manager.close"),
            true,
            in_rect(mx, my, bx + 104.0, ty, 100.0, BTN_H),
        );
    }

    /// Handles a left click; returns `true` if the Screen Manager should close.
    pub fn mouse_click(
        &mut self,
        mx: f32,
        my: f32,
        cfg: &mut SpatialGuiConfig,
        mgr: &mut ConfigManager,
        game_dir: &Path,
    ) -> bool {
        let gw = self.gui_width;
        let gh = self.gui_height;

        if self.help_open {
            let panel_w = 320.0;
            let pad = 8.0;
            let lines = if self.help_page == 0 { 8 } else { 6 };
            let h = pad + 16.0 + lines as f32 * 10.0 + pad + BTN_H + pad;
            let x = ((gw - panel_w) * 0.5).round();
            let y = ((gh - h) * 0.5).max(8.0).round();
            let ty = y + pad + 16.0 + lines as f32 * 10.0 + pad;
            let bx = x + (panel_w - 204.0) * 0.5;
            if in_rect(mx, my, bx, ty, 100.0, BTN_H) {
                self.help_page = 1 - self.help_page;
            } else if in_rect(mx, my, bx + 104.0, ty, 100.0, BTN_H) {
                self.help_open = false;
            }
            return false;
        }

        let bot_y = gh - MARGIN - BTN_H;
        if in_rect(mx, my, MARGIN, bot_y, 80.0, BTN_H) {
            cfg.save(game_dir);
            return true;
        }

        // Profile dropdown
        if let Some(sel) = self.data.selected_id.clone() {
            let dd_w = 140.0;
            let dd_x = gw - MARGIN - dd_w;
            if in_rect(mx, my, dd_x, bot_y, dd_w, BTN_H) {
                self.dropdown_open = !self.dropdown_open;
                return false;
            }
            if self.dropdown_open {
                let count = EditorProfiles::count(mgr);
                let top_y = bot_y - count as f32 * BTN_H;
                for i in 0..count {
                    let ry = top_y + i as f32 * BTN_H;
                    if in_rect(mx, my, dd_x, ry, dd_w, BTN_H) {
                        let def = EditorProfiles::default_slot(mgr);
                        let prof = if i == def {
                            None
                        } else {
                            EditorProfiles::name(mgr, i)
                        };
                        mgr.profiles.set_screen_profile(&sel, prof.as_deref());
                        mgr.save_profiles(game_dir);
                        self.dropdown_open = false;
                        return false;
                    }
                }
                self.dropdown_open = false;
            }

            let mut mbx = MARGIN + 88.0;
            for col in [
                ScreenColumn::Unsorted,
                ScreenColumn::Enabled,
                ScreenColumn::Disabled,
            ] {
                if in_rect(mx, my, mbx, bot_y, 66.0, BTN_H) {
                    self.data.move_to(cfg, &sel, col);
                    cfg.save(game_dir);
                    return false;
                }
                mbx += 70.0;
            }
        }

        let search_x = MARGIN + 130.0;
        let search_w = (gw - search_x - 190.0).max(90.0);
        let sort_x = search_x + search_w + 6.0;
        if in_rect(mx, my, sort_x, MARGIN, 34.0, BTN_H) {
            self.data.sort = self.data.sort.toggle();
            return false;
        }
        let adv_x = sort_x + 38.0;
        if in_rect(mx, my, adv_x, MARGIN, 84.0, BTN_H) {
            self.data.advanced_mode = !self.data.advanced_mode;
            return false;
        }
        let help_x = gw - MARGIN - 20.0;
        if in_rect(mx, my, help_x, MARGIN, 20.0, BTN_H) {
            self.help_open = true;
            return false;
        }

        // Column item selection
        let col_top = MARGIN + BTN_H + 10.0;
        let col_bot = gh - MARGIN - BTN_H - 8.0;
        let col_h = (col_bot - col_top).max(40.0);
        let col_gap = 8.0;
        let col_w = ((gw - MARGIN * 2.0 - col_gap * 2.0) / 3.0).max(60.0);
        for (idx, col) in [
            ScreenColumn::Unsorted,
            ScreenColumn::Enabled,
            ScreenColumn::Disabled,
        ]
        .iter()
        .enumerate()
        {
            let cx = MARGIN + idx as f32 * (col_w + col_gap);
            let items = self.data.column_items(cfg, *col);
            let mut ry = col_top + 18.0;
            for id in items {
                if ry + 14.0 > col_top + col_h {
                    break;
                }
                if in_rect(mx, my, cx + 2.0, ry, col_w - 4.0, 13.0) {
                    self.data.selected_id = Some(id);
                    return false;
                }
                ry += 14.0;
            }
        }
        false
    }

    pub fn char_typed(&mut self, ch: char) {
        if !ch.is_control() {
            self.data.search.push(ch);
        }
    }

    pub fn key_press(&mut self, key: KeyCode) -> bool {
        if key == KeyCode::Escape {
            if self.help_open {
                self.help_open = false;
                return false;
            }
            return true;
        }
        if key == KeyCode::Backspace {
            self.data.search.pop();
        }
        false
    }
}

fn in_rect(mx: f32, my: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    mx >= x && mx < x + w && my >= y && my < y + h
}
