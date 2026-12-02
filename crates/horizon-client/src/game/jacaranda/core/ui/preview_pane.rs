//! The turning item picture with its view switch and its in-game note.

use super::app::JacarandaApp;
use super::gfx::Gfx;
use super::paint::{self, ellipsize};
use super::preview::View;
use super::theme::theme;

pub struct PreviewPane;

impl PreviewPane {
    pub fn draw(app: &mut JacarandaApp, g: &mut dyn Gfx, x0: i32, y0: i32, size: i32) -> i32 {
        let t = theme();
        let (vx0, vy0) = (x0, y0);
        let (vx1, vy1) = (x0 + size, y0 + size);
        paint::outline(g, vx0 - 1, vy0 - 1, vx1 + 1, vy1 + 1, t.well_edge);
        g.preview(&app.preview, vx0, vy0, vx1, vy1);
        app.preview.rect = [vx0, vy0, vx1, vy1];
        let mx = app.ui.mx;
        let my = app.ui.my;
        let dt = app.ui.dt;
        if app.ui.drag("preview/turn", vx0, vy0, vx1, vy1) {
            let last = app.ui.floats("preview/last", 2);
            if !last[0].is_nan() {
                app.preview.yaw += (mx as f32 - last[0]) * 0.8;
                app.preview.pitch =
                    (app.preview.pitch + (my as f32 - last[1]) * 0.8).clamp(-80.0, 80.0);
            }
            let last = app.ui.floats("preview/last", 2);
            last[0] = mx as f32;
            last[1] = my as f32;
            app.preview.spin = false;
        } else {
            app.ui.floats("preview/last", 2)[0] = f32::NAN;
        }
        if app.preview.spin {
            app.preview.yaw += dt * 30.0;
        }
        if app.ui.hover(vx0, vy0, vx1, vy1) {
            app.ui.tooltip("Drag to turn it.");
        }
        let mut y = vy1 + 5;
        let offered: Vec<View> = view_labels(app.armor);
        let mut views: Vec<String> = offered
            .iter()
            .map(|view| {
                if *view == View::Slot && app.armor {
                    "Icon".to_string()
                } else {
                    super::preview::Preview::long_label(*view).to_string()
                }
            })
            .collect();
        let mut need = 0;
        let mut at = -1;
        for (i, view) in offered.iter().enumerate() {
            need += g.text_width(&views[i]) + 8;
            if *view == app.preview.view {
                at = i as i32;
            }
        }
        if need > size {
            views = offered
                .iter()
                .map(|view| {
                    if *view == View::Slot && app.armor {
                        "Icon".to_string()
                    } else {
                        super::preview::Preview::short_label(*view).to_string()
                    }
                })
                .collect();
        }
        if at < 0 {
            at = 0;
            app.preview.view = offered[0];
            app.preview.generation += 1;
        }
        let labels: Vec<&str> = views.iter().map(String::as_str).collect();
        let chosen = app
            .ui
            .segmented(g, "preview/view", x0, y, size, 17, &labels, at);
        if chosen != at {
            app.preview.view = offered[chosen as usize];
            app.preview.generation += 1;
        }
        y += 22;
        let open = app.selected();
        let examples = app.examples(open);
        let name = app.platform().item_name(&app.preview.item.clone());
        if examples.len() > 1 {
            let bw = 14;
            if app.ui.button(g, "preview/prev", x0, y, bw, 14, "<", false) {
                app.next_example(-1);
            }
            if app.ui.hover(x0, y, x0 + bw, y + 14) {
                app.ui.tooltip("The one before");
            }
            if app
                .ui
                .button(g, "preview/next", x0 + size - bw, y, bw, 14, ">", false)
            {
                app.next_example(1);
            }
            if app.ui.hover(x0 + size - bw, y, x0 + size, y + 14) {
                app.ui.tooltip("The next one");
            }
            let shown = ellipsize(g, &name, size - 2 * bw - 8);
            let at = x0 + (size - g.text_width(&shown)) / 2;
            g.text(&shown, at, y + 3, t.ink_2);
            y += 18;
        } else {
            let shown = ellipsize(g, &name, size);
            g.text(&shown, x0, y + 1, t.ink_2);
            y += 13;
        }
        let item = app.preview.item.clone();
        let enchanted = app.preview.enchanted;
        let in_game = app.in_game(&item, enchanted);
        if in_game != Some(open) {
            let note = match in_game {
                Some(entry) => format!("In game: {}", app.entry_name(entry)),
                None => "In game it gets no effects".to_string(),
            };
            let shown = ellipsize(g, &note, size);
            let link = in_game.is_some();
            let hot = link && app.ui.hover(x0, y - 2, x0 + g.text_width(&shown), y + 10);
            g.text(&shown, x0, y, if hot { t.ink_accent } else { t.ink_3 });
            if app.ui.hover(x0, y - 2, x0 + g.text_width(&shown), y + 10) {
                app.ui.tooltip(if link {
                    "Another row gives it its effects in game. Click to open it."
                } else {
                    "Nothing in the list gives it effects in game."
                });
            }
            if link
                && app.ui.click(x0, y - 2, x0 + g.text_width(&shown), y + 10)
                && let Some(entry) = in_game
            {
                app.select(entry);
            }
            y += 12;
        }
        y - y0
    }
}
/// The popup-free part of a segmented row, kept for tests of the view switch.
pub(crate) fn view_labels(armor: bool) -> Vec<View> {
    if armor {
        vec![View::Worn, View::Slot]
    } else {
        vec![View::Hand, View::Ground, View::Slot]
    }
}
