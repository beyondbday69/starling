//! `ModsScreen`: full Rust port of `com.terraformersmc.modmenu.gui.ModsScreen`,
//! `ModListWidget`, `ParentEntry`, `ChildEntry`, `IndependentEntry`, and `DescriptionListWidget`.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

use horizon_client::{
    hud::{HudAtlas, HudBatch},
    ui,
};
use winit::keyboard::KeyCode;

use super::config::{ModMenuConfig, save_and_update};
use super::draw::{
    draw_badges, draw_button, draw_mod_icon, draw_scrollbar, draw_update_badge,
    draw_wrapped_string, fit_text, showing_text, wrap_lines,
};
use super::lang::{tr, tr_args, tr_or};
use super::layout::{Layout, RIGHT_PANE_Y, Rect};
use super::list::{Row, root_counts, rows};
use super::model::{Catalog, ModInfo};
use super::search::SearchTerms;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModsAction {
    Close,
    OpenOptions,
    Configure(String),
    OpenLink(String),
    OpenFolder(PathBuf),
    OpenCredits,
}

#[derive(Clone, Debug)]
struct DescLine {
    text: String,
    indent: f32,
    color: u32,
    link: Option<DescLink>,
    update_marker: bool,
}

#[derive(Clone, Debug)]
enum DescLink {
    Url(String),
    Credits,
}

pub struct ModsScreenState {
    pub config: ModMenuConfig,
    pub catalog: Catalog,
    pub query: String,
    pub search_focused: bool,
    pub filter_options_shown: bool,
    pub selected_id: Option<String>,
    pub expanded: BTreeSet<String>,
    pub list_scroll: f32,
    pub desc_scroll: f32,
    desc_lines: Vec<DescLine>,
    desc_cached_id: Option<String>,
    desc_cached_w: i32,
    last_click: Option<(Instant, String)>,
    dragging_list_bar: bool,
    dragging_desc_bar: bool,
    game_dir: PathBuf,
}

impl ModsScreenState {
    pub fn new(game_dir: PathBuf, config: ModMenuConfig, catalog: Catalog) -> Self {
        let mut st = Self {
            config,
            catalog,
            query: String::new(),
            search_focused: true,
            filter_options_shown: false,
            selected_id: None,
            expanded: BTreeSet::new(),
            list_scroll: 0.0,
            desc_scroll: 0.0,
            desc_lines: Vec::new(),
            desc_cached_id: None,
            desc_cached_w: 0,
            last_click: None,
            dragging_list_bar: false,
            dragging_desc_bar: false,
            game_dir,
        };
        let initial = st.visible_rows();
        st.selected_id = initial.first().map(|r| r.id().to_owned());
        st
    }

    pub fn reload(&mut self, config: ModMenuConfig, catalog: Catalog) {
        self.config = config;
        self.catalog = catalog;
        self.desc_cached_id = None;
        let rows = self.visible_rows();
        if let Some(sel) = &self.selected_id {
            if !rows.iter().any(|r| r.id() == sel) {
                self.selected_id = rows.first().map(|r| r.id().to_owned());
            }
        } else {
            self.selected_id = rows.first().map(|r| r.id().to_owned());
        }
    }

    fn search_terms() -> SearchTerms {
        let d = SearchTerms::default();
        SearchTerms {
            library: tr_or("modmenu.searchTerms.library", &d.library),
            patchwork: tr_or("modmenu.searchTerms.patchwork", &d.patchwork),
            modpack: tr_or("modmenu.searchTerms.modpack", &d.modpack),
            deprecated: tr_or("modmenu.searchTerms.deprecated", &d.deprecated),
            clientside: tr_or("modmenu.searchTerms.clientside", &d.clientside),
            configurable: tr_or("modmenu.searchTerms.configurable", &d.configurable),
            has_update: tr_or("modmenu.searchTerms.hasUpdate", &d.has_update),
        }
    }

    pub fn visible_rows(&self) -> Vec<Row> {
        rows(
            &self.catalog,
            &self.config,
            &Self::search_terms(),
            &self.query,
            &self.expanded,
        )
    }

    fn layout(&self, w: f32, h: f32) -> Layout {
        Layout {
            window: [w, h],
            config_mode: self.config.config_mode,
            compact: self.config.compact_list,
        }
    }

    fn selected_mod(&self) -> Option<&ModInfo> {
        self.selected_id
            .as_deref()
            .and_then(|id| self.catalog.get(id))
    }

    fn can_configure(&self, mod_id: &str) -> bool {
        self.catalog.get(mod_id).is_some_and(|m| m.has_config)
            && !self.config.hidden_configs.contains(mod_id)
    }

    fn rebuild_desc_if_needed(&mut self, atlas: &HudAtlas, wrap_w: f32) {
        let target_w = wrap_w.round() as i32;
        if self.desc_cached_id == self.selected_id && self.desc_cached_w == target_w {
            return;
        }
        self.desc_cached_id = self.selected_id.clone();
        self.desc_cached_w = target_w;
        self.desc_scroll = 0.0;
        self.desc_lines.clear();

        let Some(m) = self.selected_mod().cloned() else {
            return;
        };
        let push_blank = |lines: &mut Vec<DescLine>| {
            lines.push(DescLine {
                text: String::new(),
                indent: 0.0,
                color: 0xFFCC_CCCC,
                link: None,
                update_marker: false,
            });
        };

        if let Some(problem) = &m.problem {
            for line in wrap_lines(atlas, problem, wrap_w) {
                self.desc_lines.push(DescLine {
                    text: line,
                    indent: 0.0,
                    color: 0xFFFF_5555,
                    link: None,
                    update_marker: false,
                });
            }
            push_blank(&mut self.desc_lines);
        }

        if !m.description.is_empty() {
            for line in wrap_lines(atlas, &m.description, wrap_w) {
                self.desc_lines.push(DescLine {
                    text: line,
                    indent: 0.0,
                    color: 0xFFCC_CCCC,
                    link: None,
                    update_marker: false,
                });
            }
        }

        if self.config.update_checker && !self.config.disable_update_checker.contains(&m.id) {
            if let Some(info) = &m.update_info
                && info.available
            {
                push_blank(&mut self.desc_lines);
                for (idx, line) in wrap_lines(atlas, &tr("modmenu.hasUpdate"), wrap_w - 11.0)
                    .into_iter()
                    .enumerate()
                {
                    self.desc_lines.push(DescLine {
                        text: line,
                        indent: 11.0,
                        color: 0xFFFF_FFFF,
                        link: None,
                        update_marker: idx == 0,
                    });
                }
                for line in wrap_lines(atlas, &tr("modmenu.experimental"), wrap_w - 16.0) {
                    self.desc_lines.push(DescLine {
                        text: line,
                        indent: 8.0,
                        color: 0xFFFF_AA00,
                        link: None,
                        update_marker: false,
                    });
                }
                let msg = info
                    .message
                    .clone()
                    .unwrap_or_else(|| tr("modmenu.downloadLink"));
                for line in wrap_lines(atlas, &msg, wrap_w - 16.0) {
                    self.desc_lines.push(DescLine {
                        text: line,
                        indent: 8.0,
                        color: if info.download_link.is_some() {
                            0xFF55_55FF
                        } else {
                            0xFFCC_CCCC
                        },
                        link: info.download_link.clone().map(DescLink::Url),
                        update_marker: false,
                    });
                }
            }
            if m.child_has_update {
                push_blank(&mut self.desc_lines);
                for (idx, line) in wrap_lines(atlas, &tr("modmenu.childHasUpdate"), wrap_w - 11.0)
                    .into_iter()
                    .enumerate()
                {
                    self.desc_lines.push(DescLine {
                        text: line,
                        indent: 11.0,
                        color: 0xFFFF_FFFF,
                        link: None,
                        update_marker: idx == 0,
                    });
                }
            }
        }

        if (!m.links.is_empty() || m.source_url.is_some()) && !self.config.hide_mod_links {
            push_blank(&mut self.desc_lines);
            self.desc_lines.push(DescLine {
                text: tr("modmenu.links"),
                indent: 0.0,
                color: 0xFFFF_FFFF,
                link: None,
                update_marker: false,
            });
            if let Some(src) = &m.source_url {
                let mut indent = 8.0;
                for line in wrap_lines(atlas, &tr("modmenu.source"), wrap_w - 16.0) {
                    self.desc_lines.push(DescLine {
                        text: line,
                        indent,
                        color: 0xFF55_55FF,
                        link: Some(DescLink::Url(src.clone())),
                        update_marker: false,
                    });
                    indent = 16.0;
                }
            }
            for (k, url) in &m.links {
                let label = tr(k);
                let mut indent = 8.0;
                for line in wrap_lines(atlas, &label, wrap_w - 16.0) {
                    self.desc_lines.push(DescLine {
                        text: line,
                        indent,
                        color: 0xFF55_55FF,
                        link: Some(DescLink::Url(url.clone())),
                        update_marker: false,
                    });
                    indent = 16.0;
                }
            }
        }

        if !self.config.hide_mod_license && !m.license.is_empty() {
            push_blank(&mut self.desc_lines);
            self.desc_lines.push(DescLine {
                text: tr("modmenu.license"),
                indent: 0.0,
                color: 0xFFFF_FFFF,
                link: None,
                update_marker: false,
            });
            for lic in &m.license {
                let mut indent = 8.0;
                for line in wrap_lines(atlas, lic, wrap_w - 16.0) {
                    self.desc_lines.push(DescLine {
                        text: line,
                        indent,
                        color: 0xFFCC_CCCC,
                        link: None,
                        update_marker: false,
                    });
                    indent = 16.0;
                }
            }
        }

        if !self.config.hide_mod_credits {
            if m.id == "minecraft" {
                push_blank(&mut self.desc_lines);
                self.desc_lines.push(DescLine {
                    text: tr("modmenu.viewCredits"),
                    indent: 0.0,
                    color: 0xFF55_55FF,
                    link: Some(DescLink::Credits),
                    update_marker: false,
                });
            } else if m.id != "java" && !m.credits.is_empty() {
                push_blank(&mut self.desc_lines);
                self.desc_lines.push(DescLine {
                    text: tr("modmenu.credits"),
                    indent: 0.0,
                    color: 0xFFFF_FFFF,
                    link: None,
                    update_marker: false,
                });
                for (role, people) in &m.credits {
                    let role_key = format!(
                        "modmenu.credits.role.{}",
                        role.replace([' ', '-'], "_").to_lowercase()
                    );
                    let role_fallback = if role.ends_with('r') {
                        format!("{role}s:")
                    } else {
                        format!("{role}:")
                    };
                    let role_label = tr_or(&role_key, &role_fallback);
                    self.desc_lines.push(DescLine {
                        text: role_label,
                        indent: 8.0,
                        color: 0xFFFF_FFFF,
                        link: None,
                        update_marker: false,
                    });
                    for person in people {
                        for line in wrap_lines(atlas, person, wrap_w - 24.0) {
                            self.desc_lines.push(DescLine {
                                text: line,
                                indent: 16.0,
                                color: 0xFFCC_CCCC,
                                link: None,
                                update_marker: false,
                            });
                        }
                    }
                }
            }
        }
    }

    pub fn draw(&mut self, batch: &mut HudBatch, atlas: &HudAtlas, cursor: (f32, f32)) {
        let (w, h) = (batch.width, batch.height);
        ui::menu_background(batch, atlas, 0.0, 0.0, w, h, true);

        let l = self.layout(w, h);
        let list_rows = self.visible_rows();
        let max_list = l.max_list_scroll(list_rows.len());
        self.list_scroll = self.list_scroll.clamp(0.0, max_list);

        // Title over left pane.
        let title = tr("modmenu.title");
        let tw = HudBatch::text_width(atlas, &title);
        batch.text(
            atlas,
            &title,
            ((l.pane_width() - tw) / 2.0).floor(),
            8.0,
            0xFFFF_FFFF,
            true,
        );

        // Drag-and-drop info over right pane.
        if !self.config.disable_drag_and_drop {
            let line1 = tr("modmenu.dropInfo.line1");
            let line2 = tr("modmenu.dropInfo.line2");
            let cx = w - l.pane_width() / 2.0;
            let w1 = HudBatch::text_width(atlas, &line1);
            let w2 = HudBatch::text_width(atlas, &line2);
            batch.text(
                atlas,
                &line1,
                (cx - w1 / 2.0).floor(),
                RIGHT_PANE_Y / 2.0 - 10.0,
                0xFFAA_AAAA,
                true,
            );
            batch.text(
                atlas,
                &line2,
                (cx - w2 / 2.0).floor(),
                RIGHT_PANE_Y / 2.0 + 1.0,
                0xFFAA_AAAA,
                true,
            );
        }

        // Search box.
        let sb = l.search_box();
        let border = if self.search_focused {
            0xFFFF_FFFF
        } else {
            0xFFA0_A0A0
        };
        batch.fill(atlas, sb.x, sb.y, sb.w, sb.h, border);
        batch.fill(
            atlas,
            sb.x + 1.0,
            sb.y + 1.0,
            sb.w - 2.0,
            sb.h - 2.0,
            0xFF00_0000,
        );
        if self.query.is_empty() {
            let hint = tr("modmenu.search");
            let shown = fit_text(atlas, &hint, sb.w - 10.0);
            batch.text(atlas, &shown, sb.x + 4.0, sb.y + 6.0, 0xFF70_7070, false);
            if self.search_focused {
                batch.text(atlas, "_", sb.x + 4.0, sb.y + 6.0, 0xFFE0_E0E0, false);
            }
        } else {
            let caret = if self.search_focused { "_" } else { "" };
            let shown = fit_text(atlas, &format!("{}{}", self.query, caret), sb.w - 10.0);
            batch.text(atlas, &shown, sb.x + 4.0, sb.y + 6.0, 0xFFE0_E0E0, false);
        }

        // Filter toggle & filter buttons.
        if !self.config.config_mode {
            let fb = l.filters_button();
            let filter_icon = if self.filter_options_shown { "v" } else { "=" };
            draw_button(batch, atlas, fb, filter_icon, cursor, true, false);

            let sort_label = format!(
                "{}: {}",
                tr("option.modmenu.sorting"),
                tr(self.config.sorting.value_key())
            );
            let libs_label = format!(
                "{}: {}",
                tr("option.modmenu.show_libraries"),
                tr(self.config.show_libraries.value_key())
            );
            let sw = HudBatch::text_width(atlas, &sort_label);
            let lw = HudBatch::text_width(atlas, &libs_label);
            let filters_w = sw + 24.0 + lw + 16.0 + 2.0;
            let count_text = showing_text(root_counts(&self.catalog, &self.config, &list_rows));
            let count_w = HudBatch::text_width(atlas, &count_text);
            let filters_x = if self.filter_options_shown && filters_w + count_w + 16.0 < sb.w + 22.0
            {
                sb.x + count_w + 8.0
            } else {
                ((l.pane_width() - filters_w) / 2.0).floor().max(0.0)
            };

            if self.filter_options_shown {
                let [rs, rl] = l.filter_buttons(sw, lw, filters_x);
                draw_button(batch, atlas, rs, &sort_label, cursor, true, false);
                draw_button(batch, atlas, rl, &libs_label, cursor, true, false);
                if count_w <= filters_x - sb.x - 4.0 {
                    batch.text(atlas, &count_text, sb.x, 52.0, 0xFFFF_FFFF, true);
                }
            } else {
                batch.text(atlas, &count_text, sb.x, 52.0, 0xFFFF_FFFF, true);
            }
        }

        // Left mod list.
        let list_r = l.list();
        batch.fill(atlas, list_r.x, list_r.y, list_r.w, list_r.h, 0x6600_0000);
        let list_start = batch.vertices.len();
        let row_h = l.row_height();
        let icon_sz = l.icon_size();

        for (idx, row) in list_rows.iter().enumerate() {
            let y = list_r.y + idx as f32 * row_h - self.list_scroll;
            if y + row_h < list_r.y || y > list_r.y + list_r.h {
                continue;
            }
            let Some(m) = self.catalog.get(row.id()) else {
                continue;
            };
            let row_rect = Rect::new(list_r.x, y, list_r.w - 6.0, row_h);
            let selected = self.selected_id.as_deref() == Some(m.id.as_str());
            let hovered =
                list_r.contains([cursor.0, cursor.1]) && row_rect.contains([cursor.0, cursor.1]);

            if selected {
                batch.fill(
                    atlas,
                    row_rect.x,
                    row_rect.y,
                    row_rect.w,
                    row_rect.h,
                    0xFFFF_FFFF,
                );
                batch.fill(
                    atlas,
                    row_rect.x + 1.0,
                    row_rect.y + 1.0,
                    row_rect.w - 2.0,
                    row_rect.h - 2.0,
                    0xFF00_0000,
                );
            } else if hovered {
                batch.fill(
                    atlas,
                    row_rect.x,
                    row_rect.y,
                    row_rect.w,
                    row_rect.h,
                    0x26FF_FFFF,
                );
            }

            let indent = match row {
                Row::Child { last, .. } => {
                    batch.fill(
                        atlas,
                        list_r.x + 8.0,
                        y,
                        1.0,
                        if *last { row_h / 2.0 } else { row_h },
                        0xFF80_8080,
                    );
                    batch.fill(
                        atlas,
                        list_r.x + 8.0,
                        y + row_h / 2.0,
                        6.0,
                        1.0,
                        0xFF80_8080,
                    );
                    14.0
                }
                _ => 0.0,
            };

            let ix = list_r.x + 4.0 + indent;
            let iy = y + 2.0;
            draw_mod_icon(batch, atlas, m, &self.config, ix, iy, icon_sz);

            if let Row::Parent {
                shown_children,
                total_children,
                expanded,
                ..
            } = row
            {
                let badge_str = if shown_children == total_children {
                    shown_children.to_string()
                } else {
                    format!("{shown_children}/{total_children}")
                };
                let bw = (HudBatch::text_width(atlas, &badge_str).ceil() + 4.0).max(9.0);
                let bh = 9.0;
                let bx = ix + icon_sz - bw;
                let by = iy + icon_sz - bh;
                batch.fill(atlas, bx, by, bw, bh, 0xFF10_7454);
                batch.fill(atlas, bx + 1.0, by + 1.0, bw - 2.0, bh - 2.0, 0xFF09_3929);
                batch.text(atlas, &badge_str, bx + 2.0, by + 1.0, 0xFFCA_CACA, false);

                if hovered {
                    batch.fill(atlas, ix, iy, icon_sz, icon_sz, 0xA090_9090);
                    let arrow = if *expanded { "v" } else { ">" };
                    let aw = HudBatch::text_width(atlas, arrow);
                    batch.text(
                        atlas,
                        arrow,
                        ix + ((icon_sz - aw) / 2.0).floor(),
                        iy + ((icon_sz - 8.0) / 2.0).floor(),
                        0xFFFF_FFFF,
                        true,
                    );
                }
            } else if hovered && self.config.quick_configure && self.can_configure(&m.id) {
                batch.fill(atlas, ix, iy, icon_sz, icon_sz, 0xA010_1010);
                let gear = "*";
                let gw = HudBatch::text_width(atlas, gear);
                batch.text(
                    atlas,
                    gear,
                    ix + ((icon_sz - gw) / 2.0).floor(),
                    iy + ((icon_sz - 8.0) / 2.0).floor(),
                    0xFFFF_FFA0,
                    true,
                );
            }

            let tx = ix + icon_sz + 4.0;
            let max_name_w = (row_rect.x + row_rect.w - tx - 4.0).max(16.0);
            let name = fit_text(atlas, &m.translated_name, max_name_w);
            batch.text(atlas, &name, tx, iy + 1.0, 0xFFFF_FFFF, false);

            let name_w = HudBatch::text_width(atlas, &name).ceil();
            let mut bx = tx + name_w + 3.0;
            if m.has_update(&self.config) || m.child_has_update {
                if bx + 9.0 < row_rect.x + row_rect.w - 4.0 {
                    draw_update_badge(batch, atlas, bx, iy + 1.0);
                    bx += 11.0;
                }
            }
            if !self.config.hide_badges {
                draw_badges(batch, atlas, bx, iy + 1.0, row_rect.x + row_rect.w - 4.0, m);
            }

            if !self.config.compact_list {
                draw_wrapped_string(
                    batch,
                    atlas,
                    &m.summary,
                    tx + 2.0,
                    iy + 11.0,
                    max_name_w - 2.0,
                    2,
                    0xFF80_8080,
                );
            } else if m.is_real && !m.version.is_empty() {
                let ver = fit_text(atlas, &m.prefixed_version(), max_name_w);
                batch.text(atlas, &ver, tx, iy + 11.0, 0xFF80_8080, false);
            }
        }
        batch.clip_since(
            list_start,
            list_r.x,
            list_r.y,
            list_r.x + list_r.w,
            list_r.y + list_r.h,
        );
        draw_scrollbar(
            batch,
            atlas,
            list_r.x + list_r.w - 6.0,
            list_r.y,
            list_r.h,
            self.list_scroll,
            max_list,
        );

        // Right pane: selected mod header, configure/link buttons, description list.
        let mut tooltip: Option<String> = None;
        let rx = l.right_pane_x();
        let desc_r = l.description();
        self.rebuild_desc_if_needed(atlas, desc_r.w - 14.0);

        if let Some(m) = self.selected_mod().cloned() {
            draw_mod_icon(batch, atlas, &m, &self.config, rx, RIGHT_PANE_Y, 32.0);
            let name_x = rx + 36.0;
            let max_title_w = (w - name_x - 28.0).max(20.0);
            let title_str = fit_text(atlas, &m.translated_name, max_title_w);
            batch.text(
                atlas,
                &title_str,
                name_x,
                RIGHT_PANE_Y + 1.0,
                0xFFFF_FFFF,
                true,
            );
            let title_w = HudBatch::text_width(atlas, &title_str).ceil();
            if cursor.0 >= name_x
                && cursor.0 <= name_x + title_w
                && cursor.1 >= RIGHT_PANE_Y
                && cursor.1 <= RIGHT_PANE_Y + 10.0
            {
                tooltip = Some(tr_args("modmenu.modIdToolTip", &[&m.id]));
            }
            if !self.config.hide_badges {
                draw_badges(
                    batch,
                    atlas,
                    name_x + title_w + 4.0,
                    RIGHT_PANE_Y + 1.0,
                    w - 28.0,
                    &m,
                );
            }
            if m.is_real && !m.version.is_empty() {
                batch.text(
                    atlas,
                    &m.prefixed_version(),
                    name_x,
                    RIGHT_PANE_Y + 12.0,
                    0xFFAA_AAAA,
                    true,
                );
            }
            if !m.authors.is_empty() {
                let auth_text = tr_args("modmenu.authorPrefix", &[&m.authors.join(", ")]);
                draw_wrapped_string(
                    batch,
                    atlas,
                    &auth_text,
                    name_x,
                    RIGHT_PANE_Y + 22.0,
                    (l.pane_width() - 40.0).max(20.0),
                    1,
                    0xFFAA_AAAA,
                );
            }

            if !self.config.hide_config_buttons {
                let cb = l.configure_button();
                let can_cfg = self.can_configure(&m.id);
                draw_button(batch, atlas, cb, "...", cursor, can_cfg, false);
                if cb.contains([cursor.0, cursor.1]) {
                    tooltip = Some(tr("modmenu.configure"));
                }
            }

            let [wb, ib] = l.link_buttons();
            let is_mc = m.id == "minecraft";
            let w_label = if is_mc {
                tr_or("menu.sendFeedback", "Send Feedback")
            } else {
                tr("modmenu.website")
            };
            let i_label = if is_mc {
                tr_or("menu.reportBugs", "Report Bugs")
            } else {
                tr("modmenu.issues")
            };
            draw_button(
                batch,
                atlas,
                wb,
                &w_label,
                cursor,
                is_mc || m.website.is_some(),
                false,
            );
            draw_button(
                batch,
                atlas,
                ib,
                &i_label,
                cursor,
                is_mc || m.issues.is_some(),
                false,
            );

            // Description scroll area.
            batch.fill(atlas, desc_r.x, desc_r.y, desc_r.w, desc_r.h, 0x4400_0000);
            let line_h = 10.0;
            let content_h = self.desc_lines.len() as f32 * line_h + 6.0;
            let max_desc = (content_h - desc_r.h).max(0.0);
            self.desc_scroll = self.desc_scroll.clamp(0.0, max_desc);

            let desc_start = batch.vertices.len();
            for (i, dl) in self.desc_lines.iter().enumerate() {
                let ly = desc_r.y + 4.0 + i as f32 * line_h - self.desc_scroll;
                if ly + line_h < desc_r.y || ly > desc_r.y + desc_r.h {
                    continue;
                }
                if dl.update_marker {
                    draw_update_badge(batch, atlas, desc_r.x + 2.0, ly);
                }
                if !dl.text.is_empty() {
                    batch.text(
                        atlas,
                        &dl.text,
                        desc_r.x + 4.0 + dl.indent,
                        ly,
                        dl.color,
                        false,
                    );
                }
            }
            batch.clip_since(
                desc_start,
                desc_r.x,
                desc_r.y,
                desc_r.x + desc_r.w,
                desc_r.y + desc_r.h,
            );
            draw_scrollbar(
                batch,
                atlas,
                desc_r.x + desc_r.w - 6.0,
                desc_r.y,
                desc_r.h,
                self.desc_scroll,
                max_desc,
            );
        }

        // Bottom buttons.
        draw_button(
            batch,
            atlas,
            l.mods_folder_button(),
            &tr("modmenu.modsFolder"),
            cursor,
            true,
            false,
        );
        draw_button(
            batch,
            atlas,
            l.options_button(),
            &tr("modmenu.options"),
            cursor,
            true,
            false,
        );
        draw_button(
            batch,
            atlas,
            l.done_button(),
            &tr_or("gui.done", "Done"),
            cursor,
            true,
            false,
        );

        if let Some(tip) = tooltip {
            let text = horizon_client::text::Text::literal(tip);
            ui::tooltip(batch, atlas, &[text], cursor);
        }
    }

    pub fn mouse_down(
        &mut self,
        w: f32,
        h: f32,
        atlas: &HudAtlas,
        cursor: (f32, f32),
        button: i32,
        shift_held: bool,
    ) -> Option<ModsAction> {
        if button != 0 {
            return None;
        }
        let p = [cursor.0, cursor.1];
        let l = self.layout(w, h);

        if l.done_button().contains(p) {
            return Some(ModsAction::Close);
        }
        if l.options_button().contains(p) {
            return Some(ModsAction::OpenOptions);
        }
        if l.mods_folder_button().contains(p) {
            return Some(ModsAction::OpenFolder(self.game_dir.join("horizon-mods")));
        }

        self.search_focused = l.search_box().contains(p);

        if !self.config.config_mode {
            if l.filters_button().contains(p) {
                self.filter_options_shown = !self.filter_options_shown;
                return None;
            }
            if self.filter_options_shown {
                let sort_label = format!(
                    "{}: {}",
                    tr("option.modmenu.sorting"),
                    tr(self.config.sorting.value_key())
                );
                let libs_label = format!(
                    "{}: {}",
                    tr("option.modmenu.show_libraries"),
                    tr(self.config.show_libraries.value_key())
                );
                let sw = HudBatch::text_width(atlas, &sort_label);
                let lw = HudBatch::text_width(atlas, &libs_label);
                let sb = l.search_box();
                let list_rows = self.visible_rows();
                let count_w = HudBatch::text_width(
                    atlas,
                    &showing_text(root_counts(&self.catalog, &self.config, &list_rows)),
                );
                let filters_w = sw + 24.0 + lw + 16.0 + 2.0;
                let filters_x = if filters_w + count_w + 16.0 < sb.w + 22.0 {
                    sb.x + count_w + 8.0
                } else {
                    ((l.pane_width() - filters_w) / 2.0).floor().max(0.0)
                };
                let [rs, rl] = l.filter_buttons(sw, lw, filters_x);
                let step = if shift_held { -1 } else { 1 };
                if rs.contains(p) {
                    self.config.sorting = self.config.sorting.cycle(step);
                    save_and_update(&self.game_dir, self.config.clone());
                    return None;
                }
                if rl.contains(p) {
                    self.config.show_libraries = self.config.show_libraries.cycle(step);
                    save_and_update(&self.game_dir, self.config.clone());
                    return None;
                }
            }
        }

        if let Some(m) = self.selected_mod().cloned() {
            if !self.config.hide_config_buttons
                && l.configure_button().contains(p)
                && self.can_configure(&m.id)
            {
                return Some(ModsAction::Configure(m.id));
            }
            let [wb, ib] = l.link_buttons();
            let is_mc = m.id == "minecraft";
            if wb.contains(p) {
                if is_mc {
                    return Some(ModsAction::OpenLink(
                        "https://aka.ms/javafeedback?ref=game".to_owned(),
                    ));
                }
                if let Some(url) = m.website {
                    return Some(ModsAction::OpenLink(url));
                }
            }
            if ib.contains(p) {
                if is_mc {
                    return Some(ModsAction::OpenLink(
                        "https://aka.ms/snapshotbugs?ref=game".to_owned(),
                    ));
                }
                if let Some(url) = m.issues {
                    return Some(ModsAction::OpenLink(url));
                }
            }
        }

        let list_r = l.list();
        if list_r.contains(p) {
            if p[0] >= list_r.x + list_r.w - 8.0 {
                self.dragging_list_bar = true;
                return None;
            }
            let list_rows = self.visible_rows();
            if let Some(idx) = l.row_at(p, self.list_scroll, list_rows.len())
                && let Some(row) = list_rows.get(idx)
            {
                let id = row.id().to_owned();
                let icon_hit = p[0] - list_r.x <= l.icon_size() + 6.0;
                let now = Instant::now();
                let is_double = self.last_click.as_ref().is_some_and(|(t, prev)| {
                    *prev == id && now.duration_since(*t).as_millis() < 250
                });
                self.last_click = Some((now, id.clone()));
                self.selected_id = Some(id.clone());

                match row {
                    Row::Parent { expanded, .. } => {
                        if icon_hit || (!self.config.quick_configure && is_double) {
                            if *expanded {
                                self.expanded.remove(&id);
                            } else {
                                self.expanded.insert(id);
                            }
                        }
                    }
                    _ => {
                        if self.config.quick_configure
                            && self.can_configure(&id)
                            && (icon_hit || is_double)
                        {
                            return Some(ModsAction::Configure(id));
                        }
                    }
                }
                return None;
            }
        }

        let desc_r = l.description();
        if desc_r.contains(p) {
            if p[0] >= desc_r.x + desc_r.w - 8.0 {
                self.dragging_desc_bar = true;
                return None;
            }
            let line_h = 10.0;
            let rel_y = p[1] - (desc_r.y + 4.0) + self.desc_scroll;
            if rel_y >= 0.0 {
                let idx = (rel_y / line_h).floor() as usize;
                if let Some(dl) = self.desc_lines.get(idx)
                    && let Some(link) = &dl.link
                {
                    return Some(match link {
                        DescLink::Url(u) => ModsAction::OpenLink(u.clone()),
                        DescLink::Credits => ModsAction::OpenCredits,
                    });
                }
            }
        }
        None
    }

    pub fn mouse_up(&mut self) {
        self.dragging_list_bar = false;
        self.dragging_desc_bar = false;
    }

    pub fn mouse_moved(&mut self, w: f32, h: f32, cursor: (f32, f32)) {
        let l = self.layout(w, h);
        if self.dragging_list_bar {
            let list_r = l.list();
            let max_s = l.max_list_scroll(self.visible_rows().len());
            let frac = ((cursor.1 - list_r.y) / list_r.h.max(1.0)).clamp(0.0, 1.0);
            self.list_scroll = frac * max_s;
        }
        if self.dragging_desc_bar {
            let desc_r = l.description();
            let content_h = self.desc_lines.len() as f32 * 10.0 + 6.0;
            let max_s = (content_h - desc_r.h).max(0.0);
            let frac = ((cursor.1 - desc_r.y) / desc_r.h.max(1.0)).clamp(0.0, 1.0);
            self.desc_scroll = frac * max_s;
        }
    }

    pub fn scroll(&mut self, w: f32, h: f32, cursor: (f32, f32), wheel: f64) {
        let p = [cursor.0, cursor.1];
        let l = self.layout(w, h);
        if l.description().contains(p) {
            let content_h = self.desc_lines.len() as f32 * 10.0 + 6.0;
            let max_s = (content_h - l.description().h).max(0.0);
            self.desc_scroll = (self.desc_scroll - wheel as f32 * 24.0).clamp(0.0, max_s);
        } else {
            let rows_len = self.visible_rows().len();
            let max_s = l.max_list_scroll(rows_len);
            self.list_scroll =
                (self.list_scroll - wheel as f32 * l.row_height() * 2.0).clamp(0.0, max_s);
        }
    }

    pub fn key_pressed(&mut self, w: f32, h: f32, key: KeyCode) -> Option<ModsAction> {
        match key {
            KeyCode::Escape => return Some(ModsAction::Close),
            KeyCode::Backspace if self.search_focused => {
                self.query.pop();
                self.list_scroll = 0.0;
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                let list_rows = self.visible_rows();
                if list_rows.is_empty() {
                    return None;
                }
                let at = self
                    .selected_id
                    .as_deref()
                    .and_then(|s| list_rows.iter().position(|r| r.id() == s));
                let next = match (key, at) {
                    (KeyCode::ArrowUp, Some(i)) => i.saturating_sub(1),
                    (KeyCode::ArrowUp, None) => list_rows.len() - 1,
                    (_, Some(i)) => (i + 1).min(list_rows.len() - 1),
                    (_, None) => 0,
                };
                self.selected_id = Some(list_rows[next].id().to_owned());
                let l = self.layout(w, h);
                self.list_scroll = l.reveal_row(self.list_scroll, next);
            }
            KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::Enter => {
                let list_rows = self.visible_rows();
                if let Some(sel) = &self.selected_id
                    && let Some(row) = list_rows.iter().find(|r| r.id() == sel)
                {
                    match (key, row) {
                        (KeyCode::ArrowLeft, Row::Parent { expanded: true, .. }) => {
                            self.expanded.remove(sel);
                        }
                        (
                            KeyCode::ArrowRight,
                            Row::Parent {
                                expanded: false, ..
                            },
                        ) => {
                            self.expanded.insert(sel.clone());
                        }
                        (KeyCode::Enter, Row::Parent { expanded, .. }) => {
                            if *expanded {
                                self.expanded.remove(sel);
                            } else {
                                self.expanded.insert(sel.clone());
                            }
                        }
                        (KeyCode::Enter, _) if !self.search_focused && self.can_configure(sel) => {
                            return Some(ModsAction::Configure(sel.clone()));
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        None
    }

    pub fn char_typed(&mut self, c: char) {
        if self.search_focused && !c.is_control() && self.query.chars().count() < 64 {
            self.query.push(c);
            self.list_scroll = 0.0;
        }
    }
}
