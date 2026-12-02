//! The floating windows: colour, gradient, confirmation, text entry and pickers.

use std::cell::RefCell;
use std::rc::Rc;

use super::super::color::{Argb, Blend, Gradient, Stop};
use super::app::JacarandaApp;
use super::gfx::Gfx;
use super::list_pane::EVERY;
use super::paint::{self, ellipsize};
use super::platform::Platform;
use super::theme::theme;
use super::ui::{Popup, Ui};

/// Which picture a row in a picker shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Icon {
    Item,
    Tag,
    Particle,
    Mod,
    None,
    Enchantment,
}

/// One row of a picker: its id, the words a player reads and its icon.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Entry {
    pub id: String,
    pub label: String,
    pub detail: Option<String>,
    pub icon: Icon,
}

impl Entry {
    pub fn new(id: impl Into<String>, label: impl Into<String>, icon: Icon) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: None,
            icon,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

thread_local! {
    /// Colours the player used lately, newest first. One window's history, so a
    /// second screen in another thread starts empty.
    static RECENT: RefCell<Vec<Argb>> = const { RefCell::new(Vec::new()) };
}

/// Paints a popup's frame and its title band and answers where the body starts.
pub fn frame(ui: &mut Ui, g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, y1: i32, title: &str) -> i32 {
    let t = theme();
    paint::window(g, x0, y0, x1, y1, 24);
    paint::heading(g, title, x0 + 9, y0 + 6, t.ink_1);
    let _ = ui;
    y0 + 24
}

/// Keeps the rows that hold every word of the query, best starts first.
pub fn filter(entries: &[Entry], query: &str) -> Vec<Entry> {
    let words: Vec<String> = query
        .trim()
        .to_lowercase()
        .split(|c: char| c.is_whitespace() || c == '_')
        .map(str::to_string)
        .collect();
    let out: Vec<Entry> = entries
        .iter()
        .filter(|e| {
            let hay = format!("{} {}", e.label, e.id.replace('_', " ")).to_lowercase();
            words
                .iter()
                .all(|word| word.is_empty() || hay.contains(word.as_str()))
        })
        .cloned()
        .collect();
    if let Some(first) = words.iter().find(|word| !word.is_empty()) {
        let mut starts = Vec::new();
        let mut rest = Vec::new();
        for entry in out {
            if entry.label.to_lowercase().starts_with(first.as_str()) {
                starts.push(entry);
            } else {
                rest.push(entry);
            }
        }
        starts.extend(rest);
        return starts;
    }
    out
}

pub fn draw_icon(
    g: &mut dyn Gfx,
    now: i64,
    platform: &dyn Platform,
    entry: &Entry,
    x: i32,
    y: i32,
) {
    match entry.icon {
        Icon::Item => g.item(&entry.id, false, x, y),
        Icon::Tag => {
            let items = platform.tag_items(&entry.id);
            if !items.is_empty() {
                let at = (now / 1000).rem_euclid(items.len() as i64) as usize;
                g.item(&items[at], false, x, y);
            }
        }
        Icon::Particle => {
            g.fill(x, y, x + 16, y + 16, Argb((-14_016_707i32) as u32));
            g.particle(&entry.id, x + 1, y + 1, 14, Argb::WHITE);
        }
        Icon::Mod => {
            let found = platform
                .item_ids()
                .into_iter()
                .find(|id| id.starts_with(&format!("{}:", entry.id)));
            match found {
                Some(item) => g.item(&item, false, x, y),
                Option::None => g.logo(x, y, 16),
            }
        }
        Icon::None => {
            let at = (now / 1000).rem_euclid(EVERY.len() as i64) as usize;
            g.item(EVERY[at], false, x, y);
        }
        Icon::Enchantment => g.item("minecraft:enchanted_book", true, x, y),
    }
}

pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Entry> {
        vec![
            Entry::new("minecraft:diamond_sword", "Diamond Sword", Icon::Item),
            Entry::new("minecraft:iron_sword", "Iron Sword", Icon::Item),
            Entry::new("minecraft:gold_ingot", "Gold Ingot", Icon::Item),
            Entry::new("c:swords", "Swords", Icon::Tag),
        ]
    }

    #[test]
    fn a_query_keeps_every_word_and_puts_starts_first() {
        let found = filter(&sample(), "sword");
        assert_eq!(found.len(), 3);
        assert_eq!(
            found[0].label, "Swords",
            "a label starting with the word wins"
        );
        assert_eq!(filter(&sample(), "gold ingot").len(), 1);
        assert_eq!(filter(&sample(), "iron_sword").len(), 1);
        assert_eq!(filter(&sample(), "").len(), 4);
        assert!(filter(&sample(), "nothing").is_empty());
    }

    #[test]
    fn colour_parsing_and_printing_round_trip() {
        let color = Argb::parse("#8E6FD1", Argb::BLACK);
        assert_eq!(color.hex(), "#8E6FD1");
        assert_eq!(clamp01(-3.0), 0.0);
        assert_eq!(clamp01(4.0), 1.0);
    }
}

use std::sync::atomic::{AtomicI32, Ordering};

static NEXT_ID: AtomicI32 = AtomicI32::new(1);

/// A fresh id for a popup's own widget state.
pub(crate) fn next_popup_id(prefix: &str) -> String {
    format!("{prefix}@{}", NEXT_ID.fetch_add(1, Ordering::Relaxed))
}

/// A scrolling list hung under the button that opened it.
pub struct ListPopup {
    labels: Vec<String>,
    selected: i32,
    x: i32,
    y: i32,
    w: i32,
    pick: Box<dyn FnMut(&mut JacarandaApp, i32)>,
    id: String,
    first: bool,
}

impl ListPopup {
    pub fn new<F>(labels: Vec<String>, selected: i32, x: i32, y: i32, w: i32, pick: F) -> Self
    where
        F: FnMut(&mut JacarandaApp, i32) + 'static,
    {
        Self {
            labels,
            selected,
            x,
            y,
            w,
            pick: Box::new(pick),
            id: next_popup_id("list"),
            first: true,
        }
    }
}

impl Popup for ListPopup {
    fn draw(&mut self, ui: &mut Ui, g: &mut dyn Gfx, app: &mut JacarandaApp) -> bool {
        let t = theme();
        let row_h = 14;
        let max_rows = ((g.screen_height() - 20) / row_h - 2).max(3);
        let rows = (self.labels.len() as i32).min(max_rows);
        let h = rows * row_h + 4;
        let x0 = self.x.min(g.screen_width() - self.w - 4);
        let mut y0 = self.y + 1;
        if y0 + h > g.screen_height() - 4 {
            y0 = 4.max(self.y - h - 22);
        }
        let (x1, y1) = (x0 + self.w, y0 + h);
        g.fill(x0 + 2, y0 + 2, x1 + 2, y1 + 2, t.shadow);
        paint::outline(g, x0, y0, x1, y1, t.window_edge);
        g.fill(x0 + 1, y0 + 1, x1 - 1, y1 - 1, t.card);
        let id = self.id.clone();
        let scroll = ui.begin_scroll(g, &id, x0 + 1, y0 + 2, x1 - 1, y1 - 2);
        if self.first && self.selected > 0 {
            ui.scroll_to(&id, self.selected * row_h, h);
        }
        let mut picked = false;
        for i in 0..self.labels.len() as i32 {
            let ry = i * row_h;
            if ry + row_h < scroll - row_h || ry > scroll + h + row_h {
                continue;
            }
            let hot = ui.hover(0, ry, self.w - 2, ry + row_h);
            if i == self.selected {
                g.fill(0, ry, self.w - 2, ry + row_h, t.row_selected);
                g.fill(0, ry, 2, ry + row_h, Argb((-6_782_229i32) as u32));
            } else if hot {
                g.fill(0, ry, self.w - 2, ry + row_h, t.row_hover);
            }
            let ink = if i == self.selected {
                t.ink_accent
            } else {
                t.ink_1
            };
            let label = ellipsize(g, &self.labels[i as usize], self.w - 14);
            g.text(&label, 6, ry + 3, ink);
            if ui.click(0, ry, self.w - 2, ry + row_h) {
                (self.pick)(app, i);
                picked = true;
            }
        }
        ui.end_scroll(
            g,
            &id,
            x0 + 1,
            y0 + 2,
            x1 - 1,
            y1 - 2,
            self.labels.len() as i32 * row_h,
        );
        self.first = false;
        if picked {
            false
        } else {
            !ui.click_outside(x0, y0, x1, y1)
        }
    }
}

/// Asks a question and answers with the index of the button pressed.
pub struct ConfirmPopup {
    title: String,
    message: String,
    buttons: Vec<String>,
    answer: Box<dyn FnMut(&mut JacarandaApp, i32)>,
    id: String,
}

impl ConfirmPopup {
    pub fn new<F>(title: &str, message: &str, buttons: &[&str], answer: F) -> Self
    where
        F: FnMut(&mut JacarandaApp, i32) + 'static,
    {
        Self {
            title: title.into(),
            message: message.into(),
            buttons: buttons.iter().map(|b| (*b).to_string()).collect(),
            answer: Box::new(answer),
            id: next_popup_id("confirm"),
        }
    }
}

impl Popup for ConfirmPopup {
    fn draw(&mut self, ui: &mut Ui, g: &mut dyn Gfx, app: &mut JacarandaApp) -> bool {
        let t = theme();
        let w = 260;
        let lines = ui.wrap(g, &self.message, w - 24);
        let h = 32 + lines.len() as i32 * 11 + 36;
        let x0 = (g.screen_width() - w) / 2;
        let y0 = (g.screen_height() - h) / 2;
        let top = frame(ui, g, x0, y0, x0 + w, y0 + h, &self.title);
        for (i, line) in lines.iter().enumerate() {
            g.text(line, x0 + 12, top + 10 + i as i32 * 11, t.ink_1);
        }
        let bw = 72;
        let bx = x0 + w - 10 - self.buttons.len() as i32 * (bw + 6) + 6;
        for (i, label) in self.buttons.clone().iter().enumerate() {
            let id = format!("{}{i}", self.id);
            if ui.button(
                g,
                &id,
                bx + i as i32 * (bw + 6),
                y0 + h - 26,
                bw,
                18,
                label,
                i + 1 == self.buttons.len(),
            ) {
                (self.answer)(app, i as i32);
                return false;
            }
        }
        true
    }
}

/// One line of text in, the same text or nothing out.
pub struct TextPopup {
    title: String,
    message: Option<String>,
    value: String,
    hint: String,
    ok: String,
    done: Box<dyn FnMut(&mut JacarandaApp, &str)>,
    id: String,
    first: bool,
}

impl TextPopup {
    pub fn new<F>(title: &str, value: &str, done: F) -> Self
    where
        F: FnMut(&mut JacarandaApp, &str) + 'static,
    {
        Self::full(title, None, value, "", "OK", done)
    }

    pub fn full<F>(
        title: &str,
        message: Option<&str>,
        value: &str,
        hint: &str,
        ok: &str,
        done: F,
    ) -> Self
    where
        F: FnMut(&mut JacarandaApp, &str) + 'static,
    {
        Self {
            title: title.into(),
            message: message.map(str::to_string),
            value: value.into(),
            hint: hint.into(),
            ok: ok.into(),
            done: Box::new(done),
            id: next_popup_id("text"),
            first: true,
        }
    }
}

impl Popup for TextPopup {
    fn draw(&mut self, ui: &mut Ui, g: &mut dyn Gfx, app: &mut JacarandaApp) -> bool {
        let t = theme();
        let w = 260;
        let lines = match &self.message {
            Some(message) => ui.wrap(g, message, w - 24),
            Option::None => Vec::new(),
        };
        let h = 84 + lines.len() as i32 * 11 + i32::from(!lines.is_empty()) * 4;
        let x0 = (g.screen_width() - w) / 2;
        let y0 = (g.screen_height() - h) / 2;
        let mut top = frame(ui, g, x0, y0, x0 + w, y0 + h, &self.title);
        for (i, line) in lines.iter().enumerate() {
            g.text(line, x0 + 12, top + 8 + i as i32 * 11, t.ink_2);
        }
        if !lines.is_empty() {
            top += lines.len() as i32 * 11 + 4;
        }
        let field = format!("{}f", self.id);
        if self.first {
            ui.focus(&field);
            self.first = false;
        }
        self.value = ui.text_field(
            g,
            Some(app.platform()),
            &field,
            x0 + 10,
            top + 8,
            w - 20,
            16,
            &self.value,
            &self.hint,
        );
        if ui.submitted(&field) && !self.value.trim().is_empty() {
            (self.done)(app, &self.value);
            return false;
        }
        let ok_w = 62.max(g.text_width(&self.ok) + 20);
        if ui.button(
            g,
            &format!("{}c", self.id),
            x0 + w - 16 - ok_w - 62,
            y0 + h - 26,
            62,
            18,
            "Cancel",
            false,
        ) {
            return false;
        }
        if ui.button(
            g,
            &format!("{}ok", self.id),
            x0 + w - 10 - ok_w,
            y0 + h - 26,
            ok_w,
            18,
            &self.ok,
            true,
        ) {
            (self.done)(app, &self.value);
            return false;
        }
        true
    }
}

const PRESET_COLORS: [i32; 30] = [
    -1,
    -724_996,
    -3_294_732,
    -5_204_246,
    -6_916_131,
    -8_495_925,
    -11_388_791,
    -12_768_666,
    -14_805_968,
    -16_777_216,
    -3_152,
    -10_138,
    -872_418,
    -30_177,
    -1_949_668,
    -42_374,
    -43_521,
    -11_141_121,
    -11_541_520,
    -9_703_270,
    -10_700_545,
    -13_676_586,
    -171,
    -11_141_291,
    -43_691,
    -5_592_406,
    -11_184_811,
    -2_130_706_433,
    -2_135_910_678,
    16_777_215,
];

/// Hue, saturation, brightness and alpha, with a hex field and the ready swatches.
pub struct ColorPopup {
    original: Argb,
    set: Box<dyn FnMut(&mut JacarandaApp, Argb)>,
    hue: f32,
    sat: f32,
    val: f32,
    alpha: i32,
    hex: String,
    id: String,
}

impl ColorPopup {
    pub fn new<F>(color: Argb, set: F) -> Self
    where
        F: FnMut(&mut JacarandaApp, Argb) + 'static,
    {
        let [hue, sat, val] = color.to_hsv();
        Self {
            original: color,
            set: Box::new(set),
            hue,
            sat,
            val,
            alpha: i32::from(color.a()),
            hex: color.hex(),
            id: next_popup_id("color"),
        }
    }

    fn color(&self) -> Argb {
        Argb::from_hsv(self.hue, self.sat, self.val, self.alpha)
    }

    fn changed(&mut self, app: &mut JacarandaApp) {
        let color = self.color();
        self.hex = color.hex();
        (self.set)(app, color);
    }

    fn set_color(&mut self, color: Argb, app: &mut JacarandaApp) {
        let [hue, sat, val] = color.to_hsv();
        self.hue = hue;
        if sat > 0.001 || val > 0.001 {
            self.sat = sat;
        }
        self.val = val;
        self.alpha = i32::from(color.a());
        self.changed(app);
    }
}

fn remember(color: Argb) {
    RECENT.with(|recent| {
        let mut recent = recent.borrow_mut();
        recent.retain(|c| *c != color);
        recent.insert(0, color);
        recent.truncate(9);
    });
}

fn recent_colors() -> Vec<Argb> {
    RECENT.with(|recent| recent.borrow().clone())
}

impl Popup for ColorPopup {
    fn draw(&mut self, ui: &mut Ui, g: &mut dyn Gfx, app: &mut JacarandaApp) -> bool {
        let t = theme();
        let (w, h) = (248, 214);
        let x0 = (g.screen_width() - w) / 2;
        let y0 = (g.screen_height() - h) / 2;
        let top = frame(ui, g, x0, y0, x0 + w, y0 + h, "Color");
        let id = self.id.clone();
        let (sx, sy) = (x0 + 10, top + 8);
        let size = 110;
        paint::outline(
            g,
            sx - 1,
            sy - 1,
            sx + size + 1,
            sy + size + 1,
            Argb((-7_371_610i32) as u32),
        );
        for x in 0..size {
            let top_color = Argb::from_hsv(self.hue, x as f32 / (size - 1) as f32, 1.0, 255);
            g.gradient_v(sx + x, sy, sx + x + 1, sy + size, top_color, Argb::BLACK);
        }
        if ui.drag(&format!("{id}sv"), sx, sy, sx + size, sy + size) {
            self.sat = clamp01((ui.lx() - sx) as f32 / (size - 1) as f32);
            self.val = clamp01(1.0 - (ui.ly() - sy) as f32 / (size - 1) as f32);
            self.changed(app);
        }
        let cx = sx + (self.sat * (size - 1) as f32).round() as i32;
        let cy = sy + ((1.0 - self.val) * (size - 1) as f32).round() as i32;
        paint::outline(g, cx - 3, cy - 3, cx + 4, cy + 4, Argb::WHITE);
        paint::outline(
            g,
            cx - 4,
            cy - 4,
            cx + 5,
            cy + 5,
            Argb((-14_016_707i32) as u32),
        );
        let hx = sx + size + 8;
        paint::outline(
            g,
            hx - 1,
            sy - 1,
            hx + 13,
            sy + size + 1,
            Argb((-7_371_610i32) as u32),
        );
        for i in 0..6 {
            let a = sy + size * i / 6;
            let b = sy + size * (i + 1) / 6;
            g.gradient_v(
                hx,
                a,
                hx + 12,
                b,
                Argb::from_hsv(i as f32 / 6.0, 1.0, 1.0, 255),
                Argb::from_hsv((i + 1) as f32 / 6.0, 1.0, 1.0, 255),
            );
        }
        if ui.drag(&format!("{id}h"), hx - 2, sy, hx + 14, sy + size) {
            self.hue = clamp01((ui.ly() - sy) as f32 / size as f32) * 0.9999;
            self.changed(app);
        }
        let hy = sy + (self.hue * size as f32).round() as i32;
        g.fill(
            hx - 2,
            hy - 1,
            hx + 14,
            hy + 1,
            Argb((-14_016_707i32) as u32),
        );
        let ax = hx + 20;
        paint::outline(
            g,
            ax - 1,
            sy - 1,
            ax + 13,
            sy + size + 1,
            Argb((-7_371_610i32) as u32),
        );
        paint::checker(g, ax, sy, ax + 12, sy + size, 3);
        g.gradient_v(
            ax,
            sy,
            ax + 12,
            sy + size,
            self.color().with_alpha(255),
            self.color().with_alpha(0),
        );
        if ui.drag(&format!("{id}a"), ax - 2, sy, ax + 14, sy + size) {
            self.alpha =
                (255.0 * clamp01(1.0 - (ui.ly() - sy) as f32 / size as f32)).round() as i32;
            self.changed(app);
        }
        let ay = sy + ((1.0 - self.alpha as f32 / 255.0) * size as f32).round() as i32;
        g.fill(
            ax - 2,
            ay - 1,
            ax + 14,
            ay + 1,
            Argb((-14_016_707i32) as u32),
        );
        let px = ax + 22;
        let pw = x0 + w - 10 - px;
        paint::ink(g, "New", px, sy, t.ink_2);
        paint::swatch(g, px, sy + 11, px + pw, sy + 31, self.color(), false);
        paint::ink(g, "Before", px, sy + 36, t.ink_2);
        paint::swatch(g, px, sy + 47, px + pw, sy + 61, self.original, false);
        if ui.click(px, sy + 47, px + pw, sy + 61) {
            self.set_color(self.original, app);
        }
        paint::ink(g, "Hex", px, sy + 68, t.ink_2);
        let field = format!("{id}hex");
        let typed = ui.text_field(
            g,
            Some(app.platform()),
            &field,
            px,
            sy + 79,
            pw,
            16,
            &self.hex,
            "#RRGGBB",
        );
        if typed != self.hex && ui.focused(&field) {
            self.hex = typed;
            let digits = self
                .hex
                .trim()
                .trim_start_matches('#')
                .trim_start_matches("0x")
                .trim_start_matches("0X");
            let readable = (digits.len() == 6 || digits.len() == 8)
                && digits.chars().all(|c| c.is_ascii_hexdigit());
            if readable {
                let parsed = Argb::parse(&self.hex, self.color());
                let [hue, sat, val] = parsed.to_hsv();
                self.hue = hue;
                self.sat = sat;
                self.val = val;
                self.alpha = i32::from(parsed.a());
                (self.set)(app, parsed);
            }
        }
        let gy = sy + size + 8;
        let cell = 12;
        let cols = 10;
        for (i, preset) in PRESET_COLORS.iter().enumerate() {
            let color = Argb(*preset as u32);
            let i = i as i32;
            let x = sx + i % cols * (cell + 2);
            let y = gy + i / cols * (cell + 2);
            let hot = ui.hover(x, y, x + cell, y + cell);
            paint::swatch(g, x, y, x + cell, y + cell, color, hot);
            if ui.click(x, y, x + cell, y + cell) {
                self.set_color(color, app);
            }
        }
        let rx = sx + cols * (cell + 2) + 6;
        for (i, color) in recent_colors().iter().take(9).enumerate() {
            let i = i as i32;
            let x = rx + i % 3 * (cell + 2);
            let y = gy + i / 3 * (cell + 2);
            let hot = ui.hover(x, y, x + cell, y + cell);
            paint::swatch(g, x, y, x + cell, y + cell, *color, hot);
            if ui.click(x, y, x + cell, y + cell) {
                self.set_color(*color, app);
            }
        }
        let by = y0 + h - 26;
        if ui.button(
            g,
            &format!("{id}cancel"),
            x0 + w - 140,
            by,
            62,
            18,
            "Cancel",
            false,
        ) {
            (self.set)(app, self.original);
            return false;
        }
        if ui.button(
            g,
            &format!("{id}done"),
            x0 + w - 72,
            by,
            62,
            18,
            "Done",
            true,
        ) {
            let color = self.color();
            remember(color);
            return false;
        }
        true
    }

    fn escape(&mut self, app: &mut JacarandaApp) -> bool {
        (self.set)(app, self.original);
        true
    }
}

const PRESET_GRADIENTS: [(&str, &[i32]); 8] = [
    ("Jacaranda", &[-923_393, -5_204_246, -8_495_925]),
    ("Gold", &[-2_622, -10_138, -874_466]),
    ("Fire", &[-3_917, -23_494, -1_949_668]),
    ("Ice", &[-1, -3_740_161, -10_043_393]),
    ("Ender", &[-268_545, -2_065_153, -6_606_890]),
    ("Ocean", &[-2_031_622, -8_392_481, -14_699_610]),
    (
        "Rainbow",
        &[-38_037, -9_923, -9_712_777, -11_692_289, -5_215_233],
    ),
    ("White", &[-1]),
];

/// Edits a gradient's stops, writing every change back as it happens.
pub struct GradientPopup {
    gradient: Rc<RefCell<Gradient>>,
    original: Gradient,
    apply: Rc<RefCell<Box<dyn FnMut(&mut JacarandaApp, &Gradient)>>>,
    selected: usize,
    id: String,
}

impl GradientPopup {
    pub fn new<F>(gradient: Gradient, apply: F) -> Self
    where
        F: FnMut(&mut JacarandaApp, &Gradient) + 'static,
    {
        Self {
            original: gradient.clone(),
            gradient: Rc::new(RefCell::new(gradient)),
            apply: Rc::new(RefCell::new(Box::new(apply))),
            selected: 0,
            id: next_popup_id("grad"),
        }
    }

    fn snapshot(&self) -> Gradient {
        self.gradient.borrow().clone()
    }

    fn changed(&self, app: &mut JacarandaApp) {
        let gradient = self.snapshot();
        let mut apply = self.apply.borrow_mut();
        apply(app, &gradient);
    }

    fn restore(&self, app: &mut JacarandaApp) {
        *self.gradient.borrow_mut() = self.original.clone();
        self.changed(app);
    }
}

impl Popup for GradientPopup {
    fn draw(&mut self, ui: &mut Ui, g: &mut dyn Gfx, app: &mut JacarandaApp) -> bool {
        let t = theme();
        let (w, h) = (280, 196);
        let x0 = (g.screen_width() - w) / 2;
        let y0 = (g.screen_height() - h) / 2;
        let top = frame(ui, g, x0, y0, x0 + w, y0 + h, "Gradient");
        let id = self.id.clone();
        let count = self.gradient.borrow().stops().len();
        if self.selected >= count {
            self.selected = count.saturating_sub(1);
        }
        let (bx0, bx1) = (x0 + 14, x0 + w - 14);
        let (by0, by1) = (top + 10, top + 32);
        paint::outline(
            g,
            bx0 - 1,
            by0 - 1,
            bx1 + 1,
            by1 + 1,
            Argb((-7_371_610i32) as u32),
        );
        paint::gradient_bar(g, bx0, by0, bx1, by1, &self.snapshot());
        let span = bx1 - bx0;
        let hy = by1 + 3;
        let mut on_handle = false;
        let stops = self.gradient.borrow().stops().to_vec();
        for (i, stop) in stops.iter().enumerate() {
            let hx = bx0 + (stop.at * span as f32).round() as i32;
            let selected = i == self.selected;
            if ui.drag(&format!("{id}stop{i}"), hx - 5, hy - 2, hx + 6, hy + 14) {
                on_handle = true;
                self.selected = i;
                let at = clamp01((ui.lx() - bx0) as f32 / span as f32);
                self.gradient.borrow_mut().stops_mut()[i].at = at;
                self.changed(app);
            }
            paint::arrow_up(
                g,
                hx - 2,
                hy,
                if selected {
                    Argb((-9_485_385i32) as u32)
                } else {
                    Argb((-7_371_610i32) as u32)
                },
            );
            paint::swatch(g, hx - 5, hy + 3, hx + 6, hy + 14, stop.color, selected);
            if selected {
                paint::outline(
                    g,
                    hx - 6,
                    hy + 2,
                    hx + 7,
                    hy + 15,
                    Argb((-9_485_385i32) as u32),
                );
            }
        }
        if !ui.mouse_is_down() {
            let keep = stops.get(self.selected).copied();
            self.gradient.borrow_mut().normalize();
            if let Some(keep) = keep
                && let Some(at) = self
                    .gradient
                    .borrow()
                    .stops()
                    .iter()
                    .position(|s| *s == keep)
            {
                self.selected = at;
            }
        }
        if !on_handle && ui.click(bx0, by0, bx1, by1) {
            let at = clamp01((ui.lx() - bx0) as f32 / span as f32);
            let stop = Stop::new(at, self.snapshot().sample(at));
            let mut gradient = self.gradient.borrow_mut();
            let stops = gradient.stops_mut();
            stops.push(stop);
            gradient.normalize();
            select_stop(&mut self.selected, &gradient, stop);
            drop(gradient);
            self.changed(app);
        }
        let ry = hy + 22;
        if self.selected < self.gradient.borrow().stops().len() {
            let stop = self.gradient.borrow().stops()[self.selected];
            let caption = format!(
                "Stop {} at {}%",
                self.selected + 1,
                (stop.at * 100.0).round() as i32
            );
            paint::ink(g, &caption, bx0, ry + 4, t.ink_2);
            let shared = Rc::clone(&self.gradient);
            let shared_apply = Rc::clone(&self.apply);
            let index = self.selected;
            ui.swatch(
                g,
                &format!("{id}sw"),
                bx0 + 100,
                ry,
                40,
                16,
                stop.color,
                move |app, color: Argb| {
                    if let Some(stop) = shared.borrow_mut().stops_mut().get_mut(index) {
                        stop.color = color;
                    }
                    let gradient = shared.borrow().clone();
                    let mut apply = shared_apply.borrow_mut();
                    apply(app, &gradient);
                },
            );
            if ui.button_enabled(
                g,
                &format!("{id}del"),
                bx0 + 148,
                ry,
                56,
                16,
                "Remove",
                false,
                count > 1,
            ) {
                self.gradient.borrow_mut().stops_mut().remove(self.selected);
                self.selected = self.selected.saturating_sub(1);
                self.changed(app);
            }
        }
        if ui.button(
            g,
            &format!("{id}rev"),
            bx1 - 56,
            ry,
            56,
            16,
            "Reverse",
            false,
        ) {
            let total = self.gradient.borrow().stops().len();
            for stop in self.gradient.borrow_mut().stops_mut() {
                stop.at = 1.0 - stop.at;
            }
            self.gradient.borrow_mut().normalize();
            self.selected = total.saturating_sub(1 + self.selected);
            self.changed(app);
        }
        let my = ry + 24;
        paint::ink(g, "Blend", bx0, my + 4, t.ink_2);
        let blends = ["Smooth", "RGB", "Hue"];
        let current = Blend::VALUES
            .iter()
            .position(|b| *b == self.gradient.borrow().blend())
            .unwrap_or(0) as i32;
        let picked = ui.segmented(
            g,
            &format!("{id}blend"),
            bx0 + 40,
            my,
            150,
            16,
            &blends,
            current,
        );
        if picked != current {
            self.gradient
                .borrow_mut()
                .set_blend(Blend::VALUES[picked as usize]);
            self.changed(app);
        }
        if ui.button(
            g,
            &format!("{id}even"),
            bx1 - 56,
            my,
            56,
            16,
            "Spread",
            false,
        ) {
            let total = self.gradient.borrow().stops().len();
            for (i, stop) in self
                .gradient
                .borrow_mut()
                .stops_mut()
                .iter_mut()
                .enumerate()
            {
                stop.at = if total == 1 {
                    0.0
                } else {
                    i as f32 / (total - 1) as f32
                };
            }
            self.changed(app);
        }
        let py = my + 24;
        let pw = (span - 28) / 8;
        for (i, (name, colors)) in PRESET_GRADIENTS.iter().enumerate() {
            let i = i as i32;
            let px = bx0 + i * (pw + 4);
            let hot = ui.hover(px, py, px + pw, py + 12);
            paint::outline(
                g,
                px,
                py,
                px + pw,
                py + 12,
                if hot {
                    Argb((-8_165_930i32) as u32)
                } else {
                    Argb((-7_371_610i32) as u32)
                },
            );
            let preset = gradient_of(colors);
            paint::gradient_bar(g, px + 1, py + 1, px + pw - 1, py + 11, &preset);
            if hot {
                ui.tooltip(name);
            }
            if ui.click(px, py, px + pw, py + 12) {
                *self.gradient.borrow_mut() = preset;
                self.selected = 0;
                self.changed(app);
            }
        }
        let by = y0 + h - 26;
        if ui.button(
            g,
            &format!("{id}cancel"),
            x0 + w - 140,
            by,
            62,
            18,
            "Cancel",
            false,
        ) {
            self.restore(app);
            return false;
        }
        !ui.button(
            g,
            &format!("{id}done"),
            x0 + w - 72,
            by,
            62,
            18,
            "Done",
            true,
        )
    }

    fn escape(&mut self, app: &mut JacarandaApp) -> bool {
        self.restore(app);
        true
    }
}

/// Where the freshly added stop ended up once the stops were re-ordered.
fn select_stop(selected: &mut usize, gradient: &Gradient, stop: Stop) {
    *selected = gradient
        .stops()
        .iter()
        .position(|s| *s == stop)
        .unwrap_or(0);
}

fn gradient_of(colors: &[i32]) -> Gradient {
    let stops: Vec<Argb> = colors.iter().map(|c| Argb(*c as u32)).collect();
    Gradient::of(&stops)
}

/// A searchable list of anything: items, tags, particles, enchantments.
pub struct PickerPopup {
    title: String,
    hint: String,
    entries: Vec<Entry>,
    pick: Box<dyn FnMut(&mut JacarandaApp, &Entry)>,
    query: String,
    shown: Option<Vec<Entry>>,
    shown_for: String,
    id: String,
}

impl PickerPopup {
    pub fn new<F>(title: &str, entries: Vec<Entry>, pick: F) -> Self
    where
        F: FnMut(&mut JacarandaApp, &Entry) + 'static,
    {
        Self::with_hint(title, "Search", entries, pick)
    }

    pub fn with_hint<F>(title: &str, hint: &str, entries: Vec<Entry>, pick: F) -> Self
    where
        F: FnMut(&mut JacarandaApp, &Entry) + 'static,
    {
        Self {
            title: title.into(),
            hint: hint.into(),
            entries,
            pick: Box::new(pick),
            query: String::new(),
            shown: None,
            shown_for: String::new(),
            id: next_popup_id("pick"),
        }
    }

    fn filtered(&mut self) -> Vec<Entry> {
        if let Some(shown) = &self.shown
            && self.query == self.shown_for
        {
            return shown.clone();
        }
        let shown = filter(&self.entries, &self.query);
        self.shown_for = self.query.clone();
        self.shown = Some(shown.clone());
        shown
    }
}

impl Popup for PickerPopup {
    fn draw(&mut self, ui: &mut Ui, g: &mut dyn Gfx, app: &mut JacarandaApp) -> bool {
        let t = theme();
        let w = 300.min(g.screen_width() - 20);
        let h = 240.min(g.screen_height() - 20);
        let x0 = (g.screen_width() - w) / 2;
        let y0 = (g.screen_height() - h) / 2;
        let top = frame(ui, g, x0, y0, x0 + w, y0 + h, &self.title);
        let id = self.id.clone();
        let field = format!("{id}q");
        if !ui.focused(&field) && self.query.is_empty() {
            ui.focus(&field);
        }
        self.query = ui.text_field(
            g,
            Some(app.platform()),
            &field,
            x0 + 8,
            top + 6,
            w - 16,
            16,
            &self.query,
            &self.hint,
        );
        let list = self.filtered();
        let (lx0, ly0, lx1, ly1) = (x0 + 8, top + 28, x0 + w - 8, y0 + h - 30);
        paint::well(g, lx0, ly0, lx1, ly1, t.card, false);
        let row_h = 20;
        let sid = format!("{id}list");
        let scroll = ui.begin_scroll(g, &sid, lx0 + 1, ly0 + 2, lx1 - 1, ly1 - 1);
        let view = ly1 - ly0 - 3;
        let first = 0.max(scroll / row_h - 1);
        let last = (list.len() as i32).min((scroll + view) / row_h + 2);
        let mut chosen = None;
        let rw = lx1 - lx0 - 2;
        let now = ui.now;
        for i in first..last {
            let entry = &list[i as usize];
            let ry = i * row_h;
            let hot = ui.hover(0, ry, rw, ry + row_h);
            if hot {
                g.fill(0, ry, rw, ry + row_h, t.row_hover);
            }
            draw_icon(g, now, app.platform(), entry, 2, ry + 2);
            let tx = 22;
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
            g.text("Nothing matches.", 6, 6, t.ink_3);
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
        let count = format!("{} of {}", list.len(), self.entries.len());
        g.text(&count, x0 + 10, y0 + h - 21, t.ink_3);
        if let Some(chosen) = chosen {
            (self.pick)(app, &chosen);
            return false;
        }
        !ui.button(
            g,
            &format!("{id}close"),
            x0 + w - 72,
            y0 + h - 26,
            62,
            18,
            "Close",
            false,
        )
    }
}
