//! A card of labelled rows: the shape every settings panel on the screen takes.

use super::super::color::{Argb, Gradient};
use super::app::JacarandaApp;
use super::gfx::Gfx;
use super::paint::{self, ellipsize};
use super::theme::theme;
use super::ui::Ui;

pub struct Form {
    id: String,
    x0: i32,
    x1: i32,
    top: i32,
    narrow: bool,
    y: i32,
    row: i32,
    open: bool,
}

impl Form {
    pub fn new(ui: &mut Ui, g: &mut dyn Gfx, id: &str, x0: i32, x1: i32) -> Self {
        Self::at(ui, g, id, x0, x1, 4)
    }

    pub fn at(ui: &mut Ui, g: &mut dyn Gfx, id: &str, x0: i32, x1: i32, top: i32) -> Self {
        let narrow = x1 - x0 < 250;
        let y = top + 6;
        let panel_key = format!("{id}#panel");
        let height = ui.ints(&panel_key, 40)[0];
        paint::card(g, x0, top, x1, top + height);
        Self {
            id: id.to_string(),
            x0,
            x1,
            top,
            narrow,
            y,
            row: 0,
            open: true,
        }
    }

    pub fn y(&self) -> i32 {
        self.y
    }

    pub fn gap(&mut self, px: i32) {
        self.y += px;
    }

    pub fn height(&self) -> i32 {
        self.y + 10
    }

    pub fn end(&mut self, ui: &mut Ui) {
        self.y += 6;
        let panel_key = format!("{}#panel", self.id);
        ui.ints(&panel_key, 40)[0] = self.y - self.top;
    }

    fn control_w(&self) -> i32 {
        if self.narrow {
            self.x1 - self.x0 - 22
        } else {
            ((self.x1 - self.x0) / 2 - 8).clamp(90, 150)
        }
    }

    fn control_x(&self) -> i32 {
        if self.narrow {
            self.x0 + 12
        } else {
            self.x1 - 10 - self.control_w()
        }
    }

    fn below(&self) -> i32 {
        if self.narrow { 12 } else { 0 }
    }

    fn row_h(&self) -> i32 {
        24 + self.below()
    }

    fn rid(&mut self, name: &str) -> String {
        let id = format!("{}/{name}#{}", self.id, self.row);
        self.row += 1;
        id
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn heading(&mut self, g: &mut dyn Gfx, text: &str) {
        if !self.open {
            return;
        }
        if self.y > self.top + 10 {
            self.y += 6;
        }
        paint::ink(g, text, self.x0 + 12, self.y + 4, theme().ink_3);
        self.y += 16;
    }

    pub fn more(&mut self, ui: &mut Ui, g: &mut dyn Gfx) -> bool {
        self.more_keyed(ui, g, "")
    }

    pub fn more_keyed(&mut self, ui: &mut Ui, g: &mut dyn Gfx, key: &str) -> bool {
        if !self.open {
            return false;
        }
        let t = theme();
        let state_key = format!("{}#more{key}", self.id);
        let ry = self.y + 3;
        let opened = ui.bools(&state_key)[0];
        let label = if opened {
            "Fewer options"
        } else {
            "More options"
        };
        let bx = self.x0 + 10;
        let w = g.text_width(label) + 26;
        let h = 18;
        let hot = ui.hover(bx, ry, bx + w, ry + h);
        let down = hot && ui.mouse_is_down();
        paint::bevel(
            g,
            bx,
            ry,
            bx + w,
            ry + h,
            t.light.with_face(if hot { t.j50 } else { t.face }),
            2,
            down,
        );
        let top = if down { ry + 2 } else { ry };
        let ink = if hot { t.ink_accent } else { t.ink_1 };
        if opened {
            paint::arrow_up(g, bx + 7, top + 6, ink);
        } else {
            paint::arrow_down(g, bx + 7, top + 6, ink);
        }
        paint::ink(g, label, bx + 17, top + 1 + (h - 2 - 2 - 8) / 2, ink);
        if hot {
            ui.tooltip(if opened {
                "Hide the rest of the settings"
            } else {
                "Show the rest of the settings"
            });
        }
        if ui.click(bx, ry, bx + w, ry + h) {
            let now = ui.bools(&state_key)[0];
            ui.bools(&state_key)[0] = !now;
        }
        self.y += h + 7;
        self.open = ui.bools(&state_key)[0];
        self.open
    }

    pub fn end_more(&mut self) {
        self.open = true;
    }

    /// The right-hand column's label row, sharing one tooltip and one ellipsis.
    fn label(&mut self, ui: &mut Ui, g: &mut dyn Gfx, text: &str, tip: Option<&str>) -> i32 {
        let t = theme();
        if self.narrow {
            let ry = self.y;
            if let Some(tip) = tip
                && ui.hover(self.x0 + 1, ry, self.x1 - 1, ry + self.row_h())
            {
                ui.tooltip(tip);
            }
            let shown = ellipsize(g, text, self.x1 - self.x0 - 24);
            paint::ink(g, &shown, self.x0 + 12, ry + 4, t.ink_1);
            ry
        } else {
            let label_w = self.control_x() - self.x0 - 18;
            self.label_width(ui, g, text, tip, label_w)
        }
    }

    fn label_width(
        &mut self,
        ui: &mut Ui,
        g: &mut dyn Gfx,
        text: &str,
        tip: Option<&str>,
        label_w: i32,
    ) -> i32 {
        let t = theme();
        let ry = self.y;
        if let Some(tip) = tip
            && ui.hover(self.x0 + 1, ry, self.x0 + 12 + label_w + 4, ry + 24)
        {
            ui.tooltip(tip);
        }
        let shown = ellipsize(g, text, label_w);
        paint::ink(g, &shown, self.x0 + 12, ry + 8, t.ink_1);
        ry
    }

    pub fn note(&mut self, ui: &mut Ui, g: &mut dyn Gfx, text: &str, color: Argb) {
        if !self.open {
            return;
        }
        for line in ui.wrap(g, text, self.x1 - self.x0 - 24) {
            g.text(&line, self.x0 + 12, self.y + 4, color);
            self.y += 11;
        }
        self.y += 6;
    }

    pub fn toggle(
        &mut self,
        ui: &mut Ui,
        g: &mut dyn Gfx,
        text: &str,
        value: bool,
        tip: Option<&str>,
    ) -> bool {
        if !self.open {
            return value;
        }
        let ry = self.label_width(ui, g, text, tip, self.x1 - 10 - 30 - 8 - (self.x0 + 12));
        let id = self.rid(text);
        let value = ui.toggle(g, &id, self.x1 - 10 - 30, ry + 4, value);
        self.y += 24;
        value
    }

    pub fn slider(
        &mut self,
        ui: &mut Ui,
        g: &mut dyn Gfx,
        text: &str,
        value: f32,
        min: f32,
        max: f32,
        default: f32,
        step: f32,
        format: &str,
        tip: Option<&str>,
    ) -> f32 {
        if !self.open {
            return value;
        }
        let shown = format!("{text}  {}", show(format, value));
        let ry = self.label(ui, g, &shown, tip);
        let id = self.rid(text);
        let below = self.below();
        let value = ui.slider(
            g,
            &id,
            self.control_x(),
            self.x1 - 10,
            ry + below + 4,
            value,
            min,
            max,
            default,
            step,
        );
        self.y += self.row_h();
        value
    }

    pub fn int_slider(
        &mut self,
        ui: &mut Ui,
        g: &mut dyn Gfx,
        text: &str,
        value: i32,
        min: i32,
        max: i32,
        default: i32,
        unit: Option<&str>,
        tip: Option<&str>,
    ) -> i32 {
        if !self.open {
            return value;
        }
        let shown = format!("{text}  {value}{}", unit.unwrap_or(""));
        let ry = self.label(ui, g, &shown, tip);
        let id = self.rid(text);
        let below = self.below();
        let v = ui.slider(
            g,
            &id,
            self.control_x(),
            self.x1 - 10,
            ry + below + 4,
            value as f32,
            min as f32,
            max as f32,
            default as f32,
            1.0,
        );
        self.y += self.row_h();
        v.round() as i32
    }

    pub fn segmented(
        &mut self,
        ui: &mut Ui,
        g: &mut dyn Gfx,
        text: &str,
        labels: &[&str],
        selected: i32,
        tip: Option<&str>,
    ) -> i32 {
        if !self.open {
            return selected;
        }
        let ry = self.label(ui, g, text, tip);
        let id = self.rid(text);
        let below = self.below();
        let control_w = self.control_w();
        let control_x = self.control_x();
        let selected = ui.segmented(
            g,
            &id,
            control_x,
            ry + below + 3,
            control_w,
            18,
            labels,
            selected,
        );
        self.y += self.row_h();
        selected
    }

    pub fn dropdown<F>(
        &mut self,
        ui: &mut Ui,
        g: &mut dyn Gfx,
        text: &str,
        labels: &[String],
        selected: i32,
        pick: F,
        tip: Option<&str>,
    ) where
        F: FnMut(&mut JacarandaApp, i32) + 'static,
    {
        if !self.open {
            return;
        }
        let ry = self.label(ui, g, text, tip);
        let id = self.rid(text);
        let below = self.below();
        let (control_x, control_w) = (self.control_x(), self.control_w());
        ui.dropdown(
            g,
            &id,
            control_x,
            ry + below + 3,
            control_w,
            18,
            labels,
            selected,
            pick,
        );
        self.y += self.row_h();
    }

    pub fn color<F>(
        &mut self,
        ui: &mut Ui,
        g: &mut dyn Gfx,
        text: &str,
        color: Argb,
        set: F,
        tip: Option<&str>,
    ) where
        F: FnMut(&mut JacarandaApp, Argb) + 'static,
    {
        if !self.open {
            return;
        }
        let ry = self.label(ui, g, text, tip);
        let id = self.rid(text);
        let below = self.below();
        let (control_x, control_w) = (self.control_x(), self.control_w());
        ui.swatch(g, &id, control_x, ry + below + 4, control_w, 16, color, set);
        self.y += self.row_h();
    }

    pub fn gradient<F>(
        &mut self,
        ui: &mut Ui,
        g: &mut dyn Gfx,
        text: &str,
        gradient: &Gradient,
        apply: F,
        tip: Option<&str>,
    ) where
        F: FnMut(&mut JacarandaApp, &Gradient) + 'static,
    {
        if !self.open {
            return;
        }
        let ry = self.label(ui, g, text, tip);
        let id = self.rid(text);
        let below = self.below();
        let (control_x, control_w) = (self.control_x(), self.control_w());
        ui.gradient(
            g,
            &id,
            control_x,
            ry + below + 4,
            control_w,
            16,
            gradient,
            apply,
        );
        self.y += self.row_h();
    }

    pub fn button(
        &mut self,
        ui: &mut Ui,
        g: &mut dyn Gfx,
        text: &str,
        button_label: &str,
        primary: bool,
        tip: Option<&str>,
    ) -> bool {
        if !self.open {
            return false;
        }
        let ry = self.label(ui, g, text, tip);
        let id = self.rid(text);
        let below = self.below();
        let (control_x, control_w) = (self.control_x(), self.control_w());
        let hit = ui.button(
            g,
            &id,
            control_x,
            ry + below + 3,
            control_w,
            18,
            button_label,
            primary,
        );
        self.y += self.row_h();
        hit
    }

    pub fn control_left(&self) -> i32 {
        self.control_x()
    }

    pub fn control_width(&self) -> i32 {
        self.control_w()
    }

    pub fn left(&self) -> i32 {
        self.x0
    }

    pub fn right(&self) -> i32 {
        self.x1
    }

    /// Reserves a band of rows and answers its top, or -1 when folded away.
    pub fn space(&mut self, h: i32) -> i32 {
        if !self.open {
            return -1;
        }
        let top = self.y;
        self.y += h;
        top
    }
}

/// Renders a `%.Nf`-style caption the way the config's own format strings read.
fn show(spec: &str, value: f32) -> String {
    let mut precision = 2;
    let mut rest = spec;
    if let Some(stripped) = spec.strip_prefix("%.")
        && let Some(end) = stripped.find('f')
    {
        precision = stripped[..end].parse().unwrap_or(2);
        rest = &stripped[end + 1..];
    }
    format!("{value:.precision$}{rest}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_keep_their_decimals_and_their_trailing_words() {
        assert_eq!(show("%.2f", 0.35), "0.35");
        assert_eq!(show("%.0f blocks", 48.4), "48 blocks");
        assert_eq!(show("%.1f s", 1.24), "1.2 s");
        assert_eq!(show("%.2fx", 1.5), "1.50x");
    }
}
