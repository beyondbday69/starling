//! The window that adds one item, a kind of item, a group, or more members.

use std::collections::BTreeSet;

use super::super::color::Argb;
use super::app::{Entry, JacarandaApp, tag_name};
use super::gfx::Gfx;
use super::paint::{self, ellipsize};
use super::platform::Platform;
use super::popups::{Entry as PopupEntry, Icon, draw_icon, filter, frame};
use super::theme::theme;
use super::ui::{Popup, Ui};

pub struct AddPopup {
    into: Option<Entry>,
    one: Vec<PopupEntry>,
    pickable: Vec<PopupEntry>,
    picked: BTreeSet<String>,
    group: bool,
    name: String,
    query: String,
    first: bool,
    shown: Option<Vec<PopupEntry>>,
    shown_for: String,
    shown_group: bool,
    id: String,
}

impl AddPopup {
    pub fn new(platform: &dyn Platform, into: Option<Entry>) -> Self {
        let mut one = Vec::new();
        let mut pickable = Vec::new();
        for id in platform.item_ids() {
            let label = platform.item_name(&id);
            let entry = PopupEntry::new(id.clone(), label, Icon::Item);
            one.push(entry.clone());
            pickable.push(entry);
        }
        for id in platform.item_tags() {
            let entry = PopupEntry::new(id.clone(), tag_name(&id), Icon::Tag).with_detail(format!(
                "Every one of them, {} items (#{id})",
                platform.tag_items(&id).len()
            ));
            one.push(entry.clone());
            pickable.push(entry);
        }
        for ns in platform.item_namespaces() {
            one.push(
                PopupEntry::new(ns.clone(), platform.mod_name(&ns), Icon::Mod)
                    .with_detail("Every item from this mod"),
            );
        }
        for id in platform.enchantment_ids() {
            let label = platform.enchantment_name(&id);
            one.push(
                PopupEntry::new(id, label, Icon::Enchantment)
                    .with_detail("Items with this enchantment (books storing it too)"),
            );
        }
        one.push(
            PopupEntry::new("", "Every item", Icon::None)
                .with_detail("All items without a style of their own"),
        );
        Self {
            group: into.is_some(),
            into,
            one,
            pickable,
            picked: BTreeSet::new(),
            name: String::new(),
            query: String::new(),
            first: true,
            shown: None,
            shown_for: String::new(),
            shown_group: false,
            id: super::popups::next_popup_id("add"),
        }
    }

    fn pick_key(entry: &PopupEntry) -> String {
        let prefix = if entry.icon == Icon::Tag {
            "tag:"
        } else {
            "item:"
        };
        format!("{prefix}{}", entry.id)
    }

    fn filtered(&mut self) -> Vec<PopupEntry> {
        if let Some(shown) = &self.shown
            && self.query == self.shown_for
            && self.shown_group == self.group
        {
            return shown.clone();
        }
        let source = if self.group {
            &self.pickable
        } else {
            &self.one
        };
        let shown = filter(source, &self.query);
        self.shown_for = self.query.clone();
        self.shown_group = self.group;
        self.shown = Some(shown.clone());
        shown
    }

    fn pick(&mut self, app: &mut JacarandaApp, entry: &PopupEntry) {
        match entry.icon {
            Icon::Tag => {
                app.add_tag(&entry.id);
            }
            Icon::Mod => {
                app.add_mod(&entry.id);
            }
            Icon::None => {
                app.add_every_item();
            }
            Icon::Enchantment => {
                app.add_enchantment(&entry.id);
            }
            _ => {
                app.add_item(&entry.id);
            }
        }
    }

    fn make(&mut self, app: &mut JacarandaApp) {
        let mut items = Vec::new();
        let mut tags = Vec::new();
        for key in &self.picked {
            match key.strip_prefix("tag:") {
                Some(tag) => tags.push(tag.to_string()),
                None => items.push(key.trim_start_matches("item:").to_string()),
            }
        }
        match self.into {
            Some(into) => app.add_to_group(into, &items, &tags),
            None => {
                let name = self.name.clone();
                app.add_group(&name, &items, &tags);
            }
        }
    }
}

impl Popup for AddPopup {
    fn draw(&mut self, ui: &mut Ui, g: &mut dyn Gfx, app: &mut JacarandaApp) -> bool {
        let t = theme();
        let w = 320.min(g.screen_width() - 20);
        let h = 280.min(g.screen_height() - 20);
        let x0 = (g.screen_width() - w) / 2;
        let y0 = (g.screen_height() - h) / 2;
        let title = match self.into {
            None => "Add".to_string(),
            Some(into) => format!("Add to {}", app.entry_name(into)),
        };
        let title = ellipsize(g, &title, w - 20);
        let top = frame(ui, g, x0, y0, x0 + w, y0 + h, &title);
        let id = self.id.clone();
        let mut y = top + 6;
        if self.into.is_none() {
            let mode = ui.segmented(
                g,
                &format!("{id}mode"),
                x0 + 8,
                y,
                w - 16,
                18,
                &["One item or kind", "A group of items"],
                i32::from(self.group),
            );
            if (mode == 1) != self.group {
                self.group = mode == 1;
                self.first = true;
            }
            y += 24;
        }
        if self.group && self.into.is_none() {
            if self.first {
                ui.focus(&format!("{id}name"));
                self.first = false;
            }
            self.name = ui.text_field(
                g,
                Some(app.platform()),
                &format!("{id}name"),
                x0 + 8,
                y,
                w - 16,
                16,
                &self.name,
                "Name the group: My weapons, Boss loot...",
            );
            y += 22;
        } else if self.first {
            ui.focus(&format!("{id}q"));
            self.first = false;
        }
        let hint = if self.group {
            "Find items to put in it"
        } else {
            "Type a name: totem, sword, apple..."
        };
        self.query = ui.text_field(
            g,
            Some(app.platform()),
            &format!("{id}q"),
            x0 + 8,
            y,
            w - 16,
            16,
            &self.query,
            hint,
        );
        y += 22;
        let list = self.filtered();
        let (lx0, ly0) = (x0 + 8, y);
        let (lx1, ly1) = (x0 + w - 8, y0 + h - 30);
        paint::well(g, lx0, ly0, lx1, ly1, t.card, false);
        let row_h = 20;
        let sid = format!("{id}list");
        let scroll = ui.begin_scroll(g, &sid, lx0 + 1, ly0 + 2, lx1 - 1, ly1 - 1);
        let view = ly1 - ly0 - 3;
        let first_row = 0.max(scroll / row_h - 1);
        let last_row = (list.len() as i32).min((scroll + view) / row_h + 2);
        let mut chosen = None;
        let rw = lx1 - lx0 - 2;
        let now = ui.now;
        for i in first_row..last_row {
            let entry = &list[i as usize];
            let ry = i * row_h;
            let hot = ui.hover(0, ry, rw, ry + row_h);
            let ticked = self.group && self.picked.contains(&Self::pick_key(entry));
            if ticked {
                g.fill(0, ry, rw, ry + row_h, t.j50);
            } else if hot {
                g.fill(0, ry, rw, ry + row_h, t.row_hover);
            }
            let mut tx = 22;
            if self.group {
                paint::outline(
                    g,
                    4,
                    ry + 5,
                    14,
                    ry + 15,
                    if ticked {
                        Argb((-9_485_385i32) as u32)
                    } else {
                        t.well_edge
                    },
                );
                g.fill(
                    5,
                    ry + 6,
                    13,
                    ry + 14,
                    if ticked {
                        Argb((-9_485_385i32) as u32)
                    } else {
                        t.field
                    },
                );
                if ticked {
                    g.fill(7, ry + 9, 9, ry + 11, Argb::WHITE);
                    g.fill(9, ry + 10, 11, ry + 12, Argb::WHITE);
                }
                tx = 40;
            }
            let ix = if self.group { 20 } else { 2 };
            draw_icon(g, now, app.platform(), entry, ix, ry + 2);
            let label = ellipsize(g, &entry.label, rw - tx - 6);
            g.text(&label, tx, ry + 2, t.ink_1);
            if let Some(detail) = &entry.detail {
                let shown = ellipsize(g, detail, rw - tx - 6);
                g.text(&shown, tx, ry + 11, t.ink_3);
            }
            if ui.click(0, ry, rw, ry + row_h) {
                chosen = Some(entry.clone());
            }
        }
        if list.is_empty() {
            g.text("Nothing by that name.", 6, 6, t.ink_3);
        }
        ui.end_scroll(
            g,
            &sid,
            lx0 + 1,
            ly0 + 2,
            lx1 - 1,
            ly1 - 1,
            list.len() as i32 * row_h,
        );
        if let Some(chosen) = chosen {
            if !self.group {
                self.pick(app, &chosen);
                return false;
            }
            let key = Self::pick_key(&chosen);
            if !self.picked.remove(&key) {
                self.picked.insert(key);
            }
        }
        let by = y0 + h - 25;
        if self.group {
            let n = self.picked.len();
            let label = match (self.into.is_some(), n) {
                (true, 0) => "Add them".to_string(),
                (true, n) => format!("Add {n}"),
                (false, 0) => "Make the group".to_string(),
                (false, n) => format!("Make the group ({n})"),
            };
            let bw = 70.max(g.text_width(&label) + 20);
            if ui.button_enabled(
                g,
                &format!("{id}make"),
                x0 + w - 8 - bw,
                by,
                bw,
                18,
                &label,
                true,
                n > 0,
            ) {
                self.make(app);
                return false;
            }
            if ui.button(
                g,
                &format!("{id}cancel"),
                x0 + w - 8 - bw - 6 - 62,
                by,
                62,
                18,
                "Cancel",
                false,
            ) {
                return false;
            }
            let note = match n {
                0 => "Tick items or kinds to put in it.".to_string(),
                1 => "1 ticked".to_string(),
                n => format!("{n} ticked"),
            };
            g.text(&note, x0 + 10, by + 5, t.ink_3);
            return true;
        }
        let count = format!("{} of {}", list.len(), self.one.len());
        g.text(&count, x0 + 10, by + 5, t.ink_3);
        !ui.button(
            g,
            &format!("{id}cancel"),
            x0 + w - 70,
            by,
            62,
            18,
            "Cancel",
            false,
        )
    }
}
