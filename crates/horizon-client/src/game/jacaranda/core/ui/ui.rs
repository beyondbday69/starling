//! Input, layers, scrolling and the widgets a page composes.

use std::collections::{HashMap, VecDeque};

use super::super::color::{Argb, Gradient};
use super::gfx::Gfx;
use super::keys;
use super::paint::{self, ellipsize};
use super::platform::Platform;
use super::text_edit::TextEdit;
use super::theme::theme;

/// A frame's worth of state one widget keeps between draws.
#[derive(Clone, Debug)]
enum Value {
    Ints(Vec<i32>),
    Floats(Vec<f32>),
    Bools(Vec<bool>),
    Texts(Vec<String>),
}

/// A window floating over the page. It owns the input while it is open.
pub trait Popup {
    /// Draws itself and answers whether it stays open.
    fn draw(&mut self, ui: &mut Ui, g: &mut dyn Gfx, app: &mut super::app::JacarandaApp) -> bool;

    /// Escape asked it to close; `true` lets it go.
    fn escape(&mut self, _app: &mut super::app::JacarandaApp) -> bool {
        true
    }
}

const SCROLL_HIT: i32 = 9;

pub struct Ui {
    pub mx: i32,
    pub my: i32,
    down: [bool; 3],
    pressed: [bool; 3],
    press_consumed: bool,
    wheel: f64,
    wheel_consumed: bool,
    key_queue: VecDeque<(i32, i32)>,
    char_queue: VecDeque<char>,
    unhandled: Vec<(i32, i32)>,
    escapes: Vec<(i32, i32)>,
    pub(crate) ox: i32,
    pub(crate) oy: i32,
    offsets: Vec<(i32, i32)>,
    clips: Vec<[i32; 4]>,
    pub(crate) clip: [i32; 4],
    pub(crate) layer: i32,
    pub(crate) input_layer: i32,
    pub dt: f32,
    pub now: i64,
    tooltip: Option<String>,
    tooltip_at: (i32, i32),
    pub(crate) active: Option<String>,
    focus: Option<String>,
    focus_seen: bool,
    submitted: Option<String>,
    state: HashMap<String, Value>,
    edits: HashMap<String, TextEdit>,
    keyboard_nav: bool,
    strip_height: i32,
    focus_box: [i32; 4],
    pending: Vec<Box<dyn Popup>>,
}

impl Default for Ui {
    fn default() -> Self {
        Self::new()
    }
}

impl Ui {
    pub fn new() -> Self {
        Self {
            mx: 0,
            my: 0,
            down: [false; 3],
            pressed: [false; 3],
            press_consumed: false,
            wheel: 0.0,
            wheel_consumed: false,
            key_queue: VecDeque::new(),
            char_queue: VecDeque::new(),
            unhandled: Vec::new(),
            escapes: Vec::new(),
            ox: 0,
            oy: 0,
            offsets: Vec::new(),
            clips: Vec::new(),
            clip: [i32::MIN, i32::MIN, i32::MAX, i32::MAX],
            layer: 0,
            input_layer: 0,
            dt: 0.0,
            now: 0,
            tooltip: None,
            tooltip_at: (0, 0),
            active: None,
            focus: None,
            focus_seen: false,
            submitted: None,
            state: HashMap::new(),
            edits: HashMap::new(),
            keyboard_nav: false,
            strip_height: 20,
            focus_box: [0; 4],
            pending: Vec::new(),
        }
    }

    pub fn mouse_moved(&mut self, x: f64, y: f64) {
        self.mx = x.floor() as i32;
        self.my = y.floor() as i32;
    }

    pub fn mouse_down(&mut self, x: f64, y: f64, button: i32) {
        self.mouse_moved(x, y);
        if (0..3).contains(&button) {
            self.down[button as usize] = true;
            self.pressed[button as usize] = true;
        }
        self.keyboard_nav = false;
    }

    pub fn mouse_up(&mut self, x: f64, y: f64, button: i32) {
        self.mouse_moved(x, y);
        if (0..3).contains(&button) {
            self.down[button as usize] = false;
        }
    }

    pub fn scroll(&mut self, x: f64, y: f64, amount: f64) {
        self.mouse_moved(x, y);
        self.wheel += amount;
    }

    pub fn key(&mut self, key: i32, mods: i32) {
        if key == keys::TAB {
            self.keyboard_nav = true;
        }
        self.key_queue.push_back((key, mods));
    }

    pub fn character(&mut self, codepoint: char) {
        self.char_queue.push_back(codepoint);
    }

    /// Starts a frame: resets the frame's counters and sets the layer that owns
    /// the input. Escape is set aside for the caller, which owns the popups.
    pub fn begin(&mut self, g: &mut dyn Gfx, dt: f32, popups: usize) {
        self.dt = dt;
        self.now = g.millis();
        self.ox = 0;
        self.oy = 0;
        self.offsets.clear();
        self.clips.clear();
        self.clip = [i32::MIN, i32::MIN, i32::MAX, i32::MAX];
        self.layer = 0;
        self.input_layer = popups as i32;
        self.tooltip = None;
        self.press_consumed = false;
        self.wheel_consumed = false;
        self.focus_seen = false;
        self.submitted = None;
        self.unhandled.clear();
        self.escapes.clear();
        let mut keep = VecDeque::new();
        while let Some(k) = self.key_queue.pop_front() {
            if k.0 == keys::ESCAPE {
                self.escapes.push(k);
            } else {
                keep.push_back(k);
            }
        }
        self.key_queue = keep;
    }

    /// The escape presses this frame, for the caller to hand to its popups.
    pub fn take_escapes(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.escapes)
    }

    pub fn close_focus(&mut self) {
        self.focus = None;
    }

    pub fn escape_unhandled(&mut self) {
        self.unhandled.push((keys::ESCAPE, 0));
    }

    pub fn unhandled_keys(&self) -> &[(i32, i32)] {
        &self.unhandled
    }

    /// Prepares a popup's turn: its own layer, its own offsets and clip.
    pub fn begin_popup(&mut self, g: &mut dyn Gfx, index: usize) {
        self.layer = index as i32 + 1;
        g.layer(self.layer);
        self.ox = 0;
        self.oy = 0;
        self.clip = [i32::MIN, i32::MIN, i32::MAX, i32::MAX];
        if index == 0 {
            let (w, h) = (g.screen_width(), g.screen_height());
            g.fill(0, 0, w, h, Argb(1_428_429_365));
        }
    }

    /// Ends a frame: the tooltip on top, then the frame's one-shot state.
    pub fn end(&mut self, g: &mut dyn Gfx, popups: usize) {
        self.layer = popups as i32 + 1;
        if self.tooltip.is_some() {
            g.layer(self.layer);
            self.draw_tooltip(g);
        }
        g.layer(0);
        if !self.focus_seen {
            self.focus = None;
        }
        while let Some(k) = self.key_queue.pop_front() {
            self.unhandled.push(k);
        }
        self.char_queue.clear();
        self.pressed = [false; 3];
        self.wheel = 0.0;
        if !self.down[0] {
            self.active = None;
        }
    }

    pub fn push_offset(&mut self, g: &mut dyn Gfx, dx: i32, dy: i32) {
        self.offsets.push((self.ox, self.oy));
        self.ox += dx;
        self.oy += dy;
        g.push(dx, dy);
    }

    pub fn pop_offset(&mut self, g: &mut dyn Gfx) {
        if let Some(o) = self.offsets.pop() {
            self.ox = o.0;
            self.oy = o.1;
        }
        g.pop();
    }

    pub fn push_clip(&mut self, g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.clips.push(self.clip);
        let sx0 = x0 + self.ox;
        let sy0 = y0 + self.oy;
        let sx1 = x1 + self.ox;
        let sy1 = y1 + self.oy;
        self.clip = [
            self.clip[0].max(sx0),
            self.clip[1].max(sy0),
            self.clip[2].min(sx1),
            self.clip[3].min(sy1),
        ];
        g.push_clip(
            self.clip[0],
            self.clip[1],
            self.clip[0].max(self.clip[2]),
            self.clip[1].max(self.clip[3]),
        );
    }

    pub fn pop_clip(&mut self, g: &mut dyn Gfx) {
        if let Some(clip) = self.clips.pop() {
            self.clip = clip;
        }
        g.pop_clip();
    }

    pub fn lx(&self) -> i32 {
        self.mx - self.ox
    }

    pub fn ly(&self) -> i32 {
        self.my - self.oy
    }

    pub fn hover(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        if self.layer != self.input_layer || (self.active.is_some() && self.down[0]) {
            return false;
        }
        let (x, y) = (self.mx, self.my);
        if x < self.clip[0] || y < self.clip[1] || x >= self.clip[2] || y >= self.clip[3] {
            return false;
        }
        let (lx, ly) = (x - self.ox, y - self.oy);
        lx >= x0 && ly >= y0 && lx < x1 && ly < y1
    }

    pub fn hot(&self, id: &str, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        self.active.as_deref() == Some(id) || self.hover(x0, y0, x1, y1)
    }

    pub fn click(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        if self.pressed[0] && !self.press_consumed && self.hover(x0, y0, x1, y1) {
            self.press_consumed = true;
            return true;
        }
        false
    }

    pub fn right_click(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        if self.pressed[1] && self.hover(x0, y0, x1, y1) {
            self.pressed[1] = false;
            return true;
        }
        false
    }

    /// A press anywhere outside the box closes the caller.
    pub fn click_outside(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        if self.pressed[0] && !self.press_consumed && self.layer == self.input_layer {
            let (lx, ly) = (self.mx - self.ox, self.my - self.oy);
            if lx >= x0 && ly >= y0 && lx < x1 && ly < y1 {
                return false;
            }
            self.press_consumed = true;
            return true;
        }
        false
    }

    pub fn drag(&mut self, id: &str, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        if self.active.as_deref() == Some(id) {
            if !self.down[0] {
                self.active = None;
                return false;
            }
            return true;
        }
        if self.click(x0, y0, x1, y1) {
            self.active = Some(id.to_string());
            return true;
        }
        false
    }

    pub fn dragging(&self, id: &str) -> bool {
        self.active.as_deref() == Some(id) && self.down[0]
    }

    pub fn mouse_is_down(&self) -> bool {
        self.down[0]
    }

    pub fn wheel(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) -> f64 {
        if self.wheel != 0.0 && !self.wheel_consumed && self.hover(x0, y0, x1, y1) {
            self.wheel_consumed = true;
            return self.wheel;
        }
        0.0
    }

    pub fn keyboard_nav(&self) -> bool {
        self.keyboard_nav
    }

    pub fn forget(&mut self, id_prefix: &str) {
        self.state.retain(|key, _| !key.starts_with(id_prefix));
        self.edits.retain(|key, _| !key.starts_with(id_prefix));
    }

    fn value(&mut self, id: &str, make: impl FnOnce() -> Value) -> &mut Value {
        self.state.entry(id.to_string()).or_insert_with(make)
    }

    pub fn ints(&mut self, id: &str, init: i32) -> &mut Vec<i32> {
        match self.value(id, || Value::Ints(vec![init])) {
            Value::Ints(v) => v,
            _ => unreachable!("a state id keeps one type"),
        }
    }

    pub fn floats(&mut self, id: &str, len: usize) -> &mut Vec<f32> {
        match self.value(id, || Value::Floats(vec![0.0; len])) {
            Value::Floats(v) => v,
            _ => unreachable!("a state id keeps one type"),
        }
    }

    pub fn bools(&mut self, id: &str) -> &mut Vec<bool> {
        match self.value(id, || Value::Bools(vec![false])) {
            Value::Bools(v) => v,
            _ => unreachable!("a state id keeps one type"),
        }
    }

    pub fn texts(&mut self, id: &str) -> &mut Vec<String> {
        match self.value(id, || Value::Texts(vec![String::new()])) {
            Value::Texts(v) => v,
            _ => unreachable!("a state id keeps one type"),
        }
    }

    pub fn edit(&mut self, id: &str) -> &mut TextEdit {
        self.edits.entry(id.to_string()).or_default()
    }

    /// A text field's buffer without creating it.
    pub fn edit_value(&self, id: &str) -> Option<String> {
        self.edits.get(id).map(TextEdit::value)
    }

    pub fn tooltip(&mut self, text: &str) {
        if !text.is_empty() {
            self.tooltip = Some(text.to_string());
            self.tooltip_at = (self.mx, self.my);
        }
    }

    fn draw_tooltip(&mut self, g: &mut dyn Gfx) {
        let Some(text) = self.tooltip.clone() else {
            return;
        };
        let max_w = 200;
        let lines = self.wrap(g, &text, max_w);
        let mut w = 0;
        for line in &lines {
            w = w.max(g.text_width(line));
        }
        let h = lines.len() as i32 * 10 + 6;
        let (mut x, mut y) = (self.tooltip_at.0 + 10, self.tooltip_at.1 + 10);
        if x + w + 8 > g.screen_width() {
            x = 2.max(self.tooltip_at.0 - w - 12);
        }
        if y + h > g.screen_height() {
            y = 2.max(self.tooltip_at.1 - h - 4);
        }
        paint::outline(g, x, y, x + w + 8, y + h, theme().edge);
        g.fill(
            x + 1,
            y + 1,
            x + w + 7,
            y + h - 1,
            Argb((-14_016_448i32) as u32),
        );
        for (i, line) in lines.iter().enumerate() {
            g.text(
                line,
                x + 4,
                y + 4 + i as i32 * 10,
                Argb((-790_534i32) as u32),
            );
        }
    }

    pub fn wrap(&self, g: &mut dyn Gfx, text: &str, width: i32) -> Vec<String> {
        let mut out = Vec::new();
        for para in text.split('\n') {
            let mut line = String::new();
            for word in para.split(' ') {
                let tried = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                if g.text_width(&tried) > width && !line.is_empty() {
                    out.push(std::mem::take(&mut line));
                    line = word.to_string();
                } else {
                    line = tried;
                }
            }
            out.push(line);
        }
        out
    }
}

impl Ui {
    /// Moves a frame's input, and the scroll that follows it, to the widgets.
    /// Popups opened by a widget are handed to the caller after the frame.
    pub fn open(&mut self, popup: Box<dyn Popup>) {
        self.pending.push(popup);
    }

    pub fn take_pending(&mut self) -> Vec<Box<dyn Popup>> {
        std::mem::take(&mut self.pending)
    }

    pub fn popup_open(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn button(
        &mut self,
        g: &mut dyn Gfx,
        _id: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        label: &str,
        primary: bool,
    ) -> bool {
        self.button_enabled(g, _id, x, y, w, h, label, primary, true)
    }

    pub fn button_enabled(
        &mut self,
        g: &mut dyn Gfx,
        _id: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        label: &str,
        primary: bool,
        enabled: bool,
    ) -> bool {
        let hot = enabled && self.hover(x, y, x + w, y + h);
        let pressed_now = hot && self.down[0];
        paint::button(g, x, y, w, h, label, primary, hot, pressed_now, enabled);
        enabled && self.click(x, y, x + w, y + h)
    }

    pub fn icon_button(
        &mut self,
        g: &mut dyn Gfx,
        _id: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        icon: &mut dyn FnMut(&mut dyn Gfx, i32, i32, i32, i32, bool),
        tip: &str,
    ) -> bool {
        let hot = self.hover(x, y, x + w, y + h);
        let pressed_now = hot && self.down[0];
        let t = theme();
        paint::bevel(
            g,
            x,
            y,
            x + w,
            y + h,
            t.light.with_face(if hot { t.j50 } else { t.face }),
            2,
            pressed_now,
        );
        let top = if pressed_now { y + 2 } else { y };
        icon(
            g,
            x + 1,
            top + 1,
            w - 2,
            h - 2 - if pressed_now { 0 } else { 2 },
            hot,
        );
        if hot {
            self.tooltip(tip);
        }
        self.click(x, y, x + w, y + h)
    }

    pub fn toggle(&mut self, g: &mut dyn Gfx, _id: &str, x: i32, y: i32, value: bool) -> bool {
        self.toggle_enabled(g, _id, x, y, value, true)
    }

    pub fn toggle_enabled(
        &mut self,
        g: &mut dyn Gfx,
        _id: &str,
        x: i32,
        y: i32,
        value: bool,
        enabled: bool,
    ) -> bool {
        let mut value = value;
        let hot = enabled && self.hover(x, y, x + 30, y + 16);
        if enabled && self.click(x - 2, y - 2, x + 30 + 2, y + 16 + 2) {
            value = !value;
        }
        paint::toggle(g, x, y, value, hot, enabled);
        value
    }

    pub fn slider(
        &mut self,
        g: &mut dyn Gfx,
        id: &str,
        x0: i32,
        x1: i32,
        y: i32,
        value: f32,
        min: f32,
        max: f32,
        default: f32,
        step: f32,
    ) -> f32 {
        let mut value = value;
        let ty = y + 5;
        let range = max - min;
        let mut frac = if range <= 0.0 {
            0.0
        } else {
            (value - min) / range
        };
        let dragging = self.drag(id, x0 - 2, y, x1 + 2, y + 16);
        let hot = self.hover(x0 - 2, y, x1 + 2, y + 16);
        if dragging {
            let span = (x1 - x0 - 10).max(1) as f32;
            let f = ((self.lx() - x0) as f32 - 5.0) / span;
            let f = f.clamp(0.0, 1.0);
            value = min + f * range;
            if step > 0.0 {
                value = ((value - min) / step).round() * step + min;
            }
            value = value.clamp(min, max);
            frac = if range <= 0.0 {
                0.0
            } else {
                (value - min) / range
            };
        }
        if hot && !dragging {
            let w = self.wheel(x0 - 2, y, x1 + 2, y + 16);
            if w != 0.0 && step > 0.0 {
                value = (value + w.signum() as f32 * step).clamp(min, max);
                frac = if range <= 0.0 {
                    0.0
                } else {
                    (value - min) / range
                };
            }
        }
        let origin = if min < 0.0 && max > 0.0 {
            -min / range
        } else {
            -1.0
        };
        let default_frac = if range <= 0.0 {
            -1.0
        } else {
            (default - min) / range
        };
        paint::slider(g, x0, x1, ty, frac, origin, default_frac, hot, dragging);
        if hot && self.right_click(x0, y, x1, y + 16) {
            value = default;
        }
        value
    }

    pub fn segmented(
        &mut self,
        g: &mut dyn Gfx,
        _id: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        labels: &[&str],
        selected: i32,
    ) -> i32 {
        let t = theme();
        let mut selected = selected;
        let n = labels.len() as i32;
        if n == 0 {
            return selected;
        }
        let mut need = Vec::with_capacity(labels.len());
        let mut total = 0;
        let mut widest = 0;
        for label in labels {
            let width = g.text_width(label) + 8;
            need.push(width);
            total += width;
            widest = widest.max(width);
        }
        let equal = widest * n <= w;
        let mut cx = x;
        let mut used = 0;
        for (i, label) in labels.iter().enumerate() {
            let i = i as i32;
            used += need[i as usize];
            let bx0 = if equal { x + w * i / n } else { cx };
            let bx1 = if equal {
                x + w * (i + 1) / n
            } else if i == n - 1 {
                x + w
            } else if total <= w {
                bx0 + need[i as usize] + (w - total) / n
            } else {
                x + (used as i64 * w as i64 / total.max(1) as i64) as i32
            };
            cx = bx1;
            let mut sel = i == selected;
            let hot = self.hover(bx0, y, bx1, y + h);
            if self.click(bx0, y, bx1, y + h) {
                selected = i;
                sel = true;
            }
            let bevel = if sel { t.pressed } else { t.light };
            let face = if sel {
                t.j100
            } else if hot {
                t.j50
            } else {
                t.face
            };
            paint::bevel(
                g,
                bx0,
                y,
                bx1 + i32::from(i < n - 1),
                y + h,
                bevel.with_face(face),
                2,
                sel,
            );
            let shown = ellipsize(g, label, bx1 - bx0 - 6);
            let top = if sel { y + 2 } else { y };
            let ty = top + 1 + (h - 2 - 2 - 8) / 2;
            let tx = bx0 + (bx1 - bx0 - g.text_width(&shown)) / 2;
            paint::ink(g, &shown, tx, ty, if sel { t.ink_accent } else { t.ink_2 });
        }
        selected
    }

    pub fn strip(
        &mut self,
        g: &mut dyn Gfx,
        _id: &str,
        x: i32,
        y: i32,
        w: i32,
        labels: &[&str],
        on: Option<&[bool]>,
        selected: i32,
    ) -> i32 {
        let t = theme();
        let mut selected = selected;
        let h = 20;
        let n = labels.len() as i32;
        if n == 0 {
            self.strip_height = 0;
            return selected;
        }
        let mut need = Vec::with_capacity(labels.len());
        let mut total = 0;
        for label in labels {
            let width = g.text_width(label) + 12;
            need.push(width);
            total += width;
        }
        let one_row = total <= w;
        let per_row = if one_row { n } else { (n + 1) / 2 };
        let rows = (n + per_row - 1) / per_row;
        self.strip_height = rows * h + (rows - 1) * 3;
        for row in 0..rows {
            let from = row * per_row;
            let to = n.min(from + per_row);
            let count = to - from;
            let mut sum = 0;
            for i in from..to {
                sum += need[i as usize];
            }
            let ry = y + row * (h + 3);
            let mut used = 0;
            let mut cx = x;
            for i in from..to {
                used += need[i as usize];
                let (bx0, bx1) = if one_row {
                    let bx0 = cx;
                    let bx1 = (bx0 + 8).max(if i == to - 1 {
                        x + w
                    } else {
                        x + (used as i64 * w as i64 / sum.max(1) as i64) as i32
                    });
                    (bx0, bx1)
                } else {
                    (x + w * (i - from) / count, x + w * (i - from + 1) / count)
                };
                cx = bx1;
                let mut sel = i == selected;
                let hot = self.hover(bx0, ry, bx1, ry + h);
                if self.click(bx0, ry, bx1, ry + h) {
                    selected = i;
                    sel = true;
                }
                let face = if sel {
                    t.j100
                } else if hot {
                    t.j50
                } else {
                    t.face
                };
                let bevel = if sel { t.pressed } else { t.light };
                paint::bevel(
                    g,
                    bx0,
                    ry,
                    bx1 + i32::from(i < to - 1),
                    ry + h,
                    bevel.with_face(face),
                    2,
                    sel,
                );
                let top = if sel { ry + 2 } else { ry };
                let label = ellipsize(g, labels[i as usize], bx1 - bx0 - 6);
                let ty = top + 1 + (h - 2 - 2 - 8) / 2;
                let tx = bx0 + (bx1 - bx0 - g.text_width(&label)) / 2;
                let ink = if sel {
                    t.ink_accent
                } else if hot {
                    t.ink_1
                } else {
                    t.ink_2
                };
                paint::ink(g, &label, tx, ty, ink);
                if let Some(on) = on
                    && on.get(i as usize).copied().unwrap_or(false)
                {
                    g.fill(
                        bx1 - 5,
                        top + 2,
                        bx1 - 2,
                        top + 4,
                        Argb((-8_165_930i32) as u32),
                    );
                }
            }
        }
        selected
    }

    pub fn strip_height(&self) -> i32 {
        self.strip_height
    }

    pub fn menu<F>(
        &mut self,
        g: &mut dyn Gfx,
        _id: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        label: &str,
        actions: &[&str],
        pick: F,
    ) where
        F: FnMut(&mut super::app::JacarandaApp, i32) + 'static,
    {
        let t = theme();
        let hot = self.hover(x, y, x + w, y + h);
        paint::bevel(
            g,
            x,
            y,
            x + w,
            y + h,
            t.light.with_face(if hot { t.j50 } else { t.face }),
            2,
            false,
        );
        let tw = g.text_width(label);
        paint::ink(
            g,
            label,
            x + (w - tw - 8) / 2,
            y + 1 + (h - 2 - 2 - 8) / 2,
            t.ink_1,
        );
        paint::arrow_down(g, x + (w + tw) / 2 - 2, y + (h - 2) / 2 - 1, t.ink_2);
        if self.click(x, y, x + w, y + h) {
            let mut width = 0;
            for action in actions {
                width = width.max(g.text_width(action) + 20);
            }
            self.open(Box::new(super::popups::ListPopup::new(
                actions.iter().map(|a| (*a).to_string()).collect(),
                -1,
                x + self.ox,
                y + h + self.oy,
                w.max(width),
                pick,
            )));
        }
    }

    pub fn dropdown<F>(
        &mut self,
        g: &mut dyn Gfx,
        _id: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        labels: &[String],
        selected: i32,
        pick: F,
    ) where
        F: FnMut(&mut super::app::JacarandaApp, i32) + 'static,
    {
        let t = theme();
        let hot = self.hover(x, y, x + w, y + h);
        paint::bevel(
            g,
            x,
            y,
            x + w,
            y + h,
            t.light.with_face(if hot { t.j50 } else { t.face }),
            2,
            false,
        );
        let shown = if selected >= 0 && (selected as usize) < labels.len() {
            labels[selected as usize].clone()
        } else {
            String::new()
        };
        let shown = ellipsize(g, &shown, w - 18);
        paint::ink(g, &shown, x + 6, y + 1 + (h - 2 - 2 - 8) / 2, t.ink_1);
        paint::arrow_down(g, x + w - 11, y + (h - 2) / 2 - 1, t.ink_2);
        if self.click(x, y, x + w, y + h) {
            let mut choices = labels.to_vec();
            if choices.is_empty() {
                choices.push(String::new());
            }
            self.open(Box::new(super::popups::ListPopup::new(
                choices,
                selected,
                x + self.ox,
                y + h + self.oy,
                w.max(90),
                pick,
            )));
        }
    }
}

impl Ui {
    pub fn text_field(
        &mut self,
        g: &mut dyn Gfx,
        platform: Option<&dyn Platform>,
        id: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        value: &str,
        placeholder: &str,
    ) -> String {
        let t = theme();
        let mut focused = self.focused(id);
        if !focused && self.edit(id).value() != value {
            self.edit(id).set(value);
        }
        let hot = self.hover(x, y, x + w, y + h);
        if self.click(x, y, x + w, y + h) {
            if !focused {
                self.focus = Some(id.to_string());
                focused = true;
                self.edit(id).select_all();
            } else {
                let text_x = x + 4;
                let px = self.lx();
                let at = caret_at(g, self.edit(id), text_x, px);
                let edit = self.edit(id);
                edit.caret = at;
                edit.anchor = at;
            }
        }
        if focused {
            self.focus_seen = true;
            self.focus_box = [x + self.ox, y + self.oy, x + w + self.ox, y + h + self.oy];
            let typed: Vec<char> = std::mem::take(&mut self.char_queue).into_iter().collect();
            let pressed: Vec<(i32, i32)> =
                std::mem::take(&mut self.key_queue).into_iter().collect();
            let mut submitted = false;
            for c in typed {
                let mut buf = [0u8; 4];
                self.edit(id).type_text(c.encode_utf8(&mut buf));
            }
            for (key, mods) in pressed {
                if key == keys::ENTER || key == keys::KP_ENTER || key == keys::TAB {
                    if key != keys::TAB {
                        submitted = true;
                    }
                    self.focus = None;
                    focused = false;
                } else {
                    self.edit(id).key(key, mods, platform);
                }
            }
            if submitted {
                self.submitted = Some(id.to_string());
            }
        }
        paint::well(g, x, y, x + w, y + h, t.field, focused || hot);
        let now = self.now;
        // Keep the caret's pixel inside the field, then draw from a snapshot so
        // the clip stack can be touched while the buffer is out of scope.
        let (text, caret_px, selection) = {
            let edit = self.edit(id);
            let caret_chars = edit.caret();
            let caret_px = g.text_width(&edit.prefix(caret_chars));
            let room = w - 10;
            if caret_px - edit.scroll > room {
                edit.scroll = caret_px - room;
            } else if caret_px < edit.scroll {
                edit.scroll = caret_px;
            }
            let selection = (focused && edit.has_selection())
                .then(|| (edit.caret.min(edit.anchor), edit.caret.max(edit.anchor)));
            let text = edit.value();
            let caret_px = g.text_width(&edit.prefix(caret_chars));
            (text, caret_px, selection)
        };
        let scroll = self.edit(id).scroll;
        let tx = x + 4;
        let ty = y + (h - 8) / 2;
        let sx = tx - scroll;
        self.push_clip(g, x + 2, y + 1, x + w - 2, y + h - 1);
        if text.is_empty() && !focused {
            g.text(placeholder, tx, ty, t.ink_off);
        } else {
            if let Some((a, b)) = selection {
                let ax = sx + g.text_width(&text.chars().take(a).collect::<String>());
                let bx = sx + g.text_width(&text.chars().take(b).collect::<String>());
                g.fill(ax, ty - 1, bx, ty + 9, Argb((-2_504_962i32) as u32));
            }
            g.text(&text, sx, ty, t.ink_1);
            if focused && now / 500 % 2 == 0 {
                let cx = sx + caret_px;
                g.fill(cx, ty - 1, cx + 1, ty + 9, Argb((-9_485_385i32) as u32));
            }
        }
        self.pop_clip(g);
        self.edit(id).value()
    }

    pub fn submitted(&self, id: &str) -> bool {
        self.submitted.as_deref() == Some(id)
    }

    pub fn focused(&self, id: &str) -> bool {
        self.focus.as_deref() == Some(id)
    }

    pub fn typing(&self) -> bool {
        self.focus.is_some()
    }

    pub fn typing_text(&self) -> Option<String> {
        self.focus.as_ref().and_then(|id| self.edit_value(id))
    }

    pub fn typing_box(&self) -> [i32; 4] {
        self.focus_box
    }

    pub fn focus(&mut self, id: &str) {
        self.focus = Some(id.to_string());
    }

    pub fn swatch<F>(
        &mut self,
        g: &mut dyn Gfx,
        _id: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: Argb,
        set: F,
    ) where
        F: FnMut(&mut super::app::JacarandaApp, Argb) + 'static,
    {
        let hot = self.hover(x, y, x + w, y + h);
        paint::swatch(g, x, y, x + w, y + h, color, hot);
        if hot {
            self.tooltip(&color.hex());
        }
        if self.click(x, y, x + w, y + h) {
            self.open(Box::new(super::popups::ColorPopup::new(color, set)));
        }
    }

    pub fn gradient<F>(
        &mut self,
        g: &mut dyn Gfx,
        _id: &str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        gradient: &Gradient,
        apply: F,
    ) where
        F: FnMut(&mut super::app::JacarandaApp, &Gradient) + 'static,
    {
        let t = theme();
        let hot = self.hover(x, y, x + w, y + h);
        paint::outline(
            g,
            x,
            y,
            x + w,
            y + h,
            if hot {
                Argb((-9_485_385i32) as u32)
            } else {
                t.edge
            },
        );
        paint::gradient_bar(g, x + 1, y + 1, x + w - 1, y + h - 1, gradient);
        if self.click(x, y, x + w, y + h) {
            self.open(Box::new(super::popups::GradientPopup::new(
                gradient.clone(),
                apply,
            )));
        }
    }

    pub fn begin_scroll(
        &mut self,
        g: &mut dyn Gfx,
        id: &str,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
    ) -> i32 {
        let key = format!("{id}#scroll");
        let content = self.floats(&key, 4)[1];
        let view = y1 - y0;
        let max_scroll = (content - view as f32).max(0.0);
        if max_scroll > 0.0 {
            let thumb_h = thumb_height(view, content);
            let drag_id = format!("{id}#bar");
            let was = self.active.as_deref() == Some(drag_id.as_str());
            if self.drag(&drag_id, x1 - 9, y0, x1, y1) {
                let scroll = self.floats(&key, 4)[0];
                let thumb_y = y0 + ((view - thumb_h) as f32 * (scroll / max_scroll)).round() as i32;
                let my = self.ly();
                let grab = {
                    let s = self.floats(&key, 4);
                    if !was {
                        s[3] = if my >= thumb_y && my < thumb_y + thumb_h {
                            (my - thumb_y) as f32
                        } else {
                            thumb_h as f32 / 2.0
                        };
                    }
                    s[3]
                };
                let f = (my - y0) as f32 - grab;
                let span = (view - thumb_h).max(1) as f32;
                let value = (f / span * max_scroll).clamp(0.0, max_scroll);
                let s = self.floats(&key, 4);
                s[2] = value;
                s[0] = value;
            }
        }
        let w = self.wheel(x0, y0, x1, y1);
        let dt = self.dt;
        let s = self.floats(&key, 4);
        if w != 0.0 {
            s[2] = (s[2] - w as f32 * 24.0).clamp(0.0, max_scroll);
        }
        s[2] = s[2].clamp(0.0, max_scroll);
        s[0] += (s[2] - s[0]) * (dt * 18.0).min(1.0);
        if (s[2] - s[0]).abs() < 0.5 {
            s[0] = s[2];
        }
        let scroll = s[0].round() as i32;
        self.push_clip(g, x0, y0, x1, y1);
        self.push_offset(g, x0, y0 - scroll);
        scroll
    }

    pub fn end_scroll(
        &mut self,
        g: &mut dyn Gfx,
        id: &str,
        _x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        content_height: i32,
    ) {
        let t = theme();
        self.pop_offset(g);
        self.pop_clip(g);
        let key = format!("{id}#scroll");
        let view = y1 - y0;
        let s = self.floats(&key, 4);
        s[1] = content_height as f32;
        if content_height > view {
            let max_scroll = (content_height - view) as f32;
            s[0] = s[0].clamp(0.0, max_scroll);
            let thumb_h = thumb_height(view, content_height as f32);
            let thumb_y = y0 + ((view - thumb_h) as f32 * (s[0] / max_scroll)).round() as i32;
            let bar_id = format!("{id}#bar");
            let hot = self.dragging(&bar_id) || self.hover(x1 - 9, y0, x1, y1);
            let bar_x = x1 - 5;
            g.fill(bar_x + 1, y0 + 1, bar_x + 3, y1 - 1, t.scroll_track);
            g.fill(
                if hot { bar_x - 1 } else { bar_x },
                thumb_y,
                bar_x + 4,
                thumb_y + thumb_h,
                if hot {
                    t.scroll_thumb_hot
                } else {
                    t.scroll_thumb
                },
            );
        }
    }

    /// Brings a row into view without a frame of animation.
    pub fn scroll_to(&mut self, id: &str, y: i32, view_height: i32) {
        let key = format!("{id}#scroll");
        let s = self.floats(&key, 4);
        if (y as f32) < s[2] {
            s[2] = y as f32;
        } else if y as f32 > s[2] + view_height as f32 - 30.0 {
            s[2] = y as f32 - view_height as f32 + 30.0;
        }
    }
}

fn thumb_height(view: i32, content: f32) -> i32 {
    (view as f32 * view as f32 / content.max(1.0))
        .round()
        .max(16.0) as i32
}

fn caret_at(g: &mut dyn Gfx, edit: &TextEdit, text_x: i32, px: i32) -> usize {
    let target = px - text_x + edit.scroll;
    let mut previous = 0;
    for i in 0..=edit.len() {
        let width = g.text_width(&edit.prefix(i));
        if width >= target {
            if i > 0 && width - target > target - previous {
                return i - 1;
            }
            return i;
        }
        previous = width;
    }
    edit.len()
}
