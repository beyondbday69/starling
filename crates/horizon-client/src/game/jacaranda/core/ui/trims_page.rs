//! The glowing-trims page of the armor workspace.

use super::app::JacarandaApp;
use super::effects_page;
use super::form::Form;
use super::gfx::Gfx;
use super::paint::{self, ellipsize};
use super::theme::theme;

pub struct TrimsPage;

impl TrimsPage {
    pub fn draw(app: &mut JacarandaApp, g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, y1: i32) {
        let t = theme();
        let hx = x0 + 10;
        paint::heading(g, "Glowing trims", hx, y0 + 9, t.ink_1);
        let subtitle = ellipsize(
            g,
            "Trims on worn armor: yours, others' and armor stands'.",
            x1 - hx - 10,
        );
        g.text(&subtitle, hx, y0 + 23, t.ink_3);
        let top = y0 + 36;
        g.fill(x0 + 8, top - 1, x1 - 8, top, t.sep);
        let sid = "trims/scroll";
        app.ui.begin_scroll(g, sid, x0, top, x1, y1);
        let mut f = Form::new(&mut app.ui, g, "trims", 8, x1 - x0 - 10);
        let enabled = app.config.trims.enabled;
        let enabled = f.toggle(
            &mut app.ui,
            g,
            "Glowing trims",
            enabled,
            Some("Trims drawn brighter than the light around them."),
        );
        if enabled != app.config.trims.enabled {
            app.config.trims.enabled = enabled;
            app.changed();
        }
        if enabled {
            let before = app.config.trims.strength;
            let after = f.slider(
                &mut app.ui,
                g,
                "Brightness",
                before,
                0.1,
                1.0,
                1.0,
                0.05,
                "%.2f",
                None,
            );
            app.config.trims.strength = effects_page::edit(app, before, after);
            let pulse = app.config.trims.pulse;
            let pulse = f.toggle(
                &mut app.ui,
                g,
                "Pulse",
                pulse,
                Some("The glow breathes in and out."),
            );
            if pulse != app.config.trims.pulse {
                app.config.trims.pulse = pulse;
                app.changed();
            }
            if pulse {
                let before = app.config.trims.speed;
                let after = f.slider(
                    &mut app.ui,
                    g,
                    "Speed",
                    before,
                    0.1,
                    2.0,
                    0.5,
                    0.05,
                    "%.2f a second",
                    None,
                );
                app.config.trims.speed = effects_page::edit(app, before, after);
                let before = app.config.trims.depth;
                let after = f.slider(
                    &mut app.ui,
                    g,
                    "Fade between",
                    before,
                    0.0,
                    1.0,
                    0.8,
                    0.05,
                    "%.2f",
                    Some("1 fades all the way back to the light around it."),
                );
                app.config.trims.depth = effects_page::edit(app, before, after);
            }
        }
        f.note(
            &mut app.ui,
            g,
            "Every trim the game draws glows: mod and data pack trims, resource packs' trims, and with shader packs.",
            t.ink_3,
        );
        f.end(&mut app.ui);
        let height = f.height();
        app.ui.end_scroll(g, sid, x0, top, x1, y1, height);
    }
}
