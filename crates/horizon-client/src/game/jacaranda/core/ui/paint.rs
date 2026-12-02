//! Small paint routines shared by every page: outlines, bevels, wells and glyphs.

use super::super::color::{Argb, Gradient, round};
use super::gfx::Gfx;
use super::theme::{Bevel, Theme, theme};

const fn c(value: i32) -> Argb {
    Argb(value as u32)
}

/// The checkerboard behind anything that can be translucent.
const CHECKER: Argb = c(-2_501_406);

pub fn outline(g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, y1: i32, color: Argb) {
    if x1 - x0 >= 2 && y1 - y0 >= 2 {
        g.fill(x0, y0, x1, y0 + 1, color);
        g.fill(x0, y1 - 1, x1, y1, color);
        g.fill(x0, y0 + 1, x0 + 1, y1 - 1, color);
        g.fill(x1 - 1, y0 + 1, x1, y1 - 1, color);
    } else {
        g.fill(x0, y0, x1, y1, color);
    }
}

pub fn bevel(
    g: &mut dyn Gfx,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    b: Bevel,
    depth: i32,
    pressed: bool,
) {
    let top = if pressed { y0 + depth } else { y0 };
    let band = if pressed { 0 } else { depth };
    outline(g, x0, top, x1, y1, b.outline);
    let fx0 = x0 + 1;
    let fx1 = x1 - 1;
    let fy0 = top + 1;
    let fy1 = y1 - 1 - band;
    if fx1 - fx0 >= 2 && fy1 - fy0 >= 2 {
        g.fill(fx0, fy0, fx1, fy0 + 1, b.highlight);
        g.fill(fx0, fy0 + 1, fx0 + 1, fy1 - 1, b.highlight);
        g.fill(fx1 - 1, fy0 + 1, fx1, fy1 - 1, b.highlight);
        g.fill(fx0, fy1 - 1, fx1, fy1, b.shine);
        g.fill(fx0 + 1, fy0 + 1, fx1 - 1, fy1 - 1, b.face);
        if band > 0 {
            g.fill(fx0, fy1, fx1, y1 - 1, b.depth);
        }
    } else {
        g.fill(fx0, fy0, fx1, y1 - 1, b.face);
    }
}

pub fn window(g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, y1: i32, title_height: i32) {
    let t = theme();
    g.fill(x0 + 4, y0 + 4, x1 + 4, y1 + 4, t.shadow);
    g.fill(x0 + 2, y0 + 2, x1 + 2, y1 + 2, t.shadow);
    outline(g, x0, y0, x1, y1, t.window_edge);
    g.fill(x0 + 1, y0 + 1, x1 - 1, y0 + title_height - 2, t.titlebar);
    g.fill(
        x0 + 1,
        y0 + title_height - 2,
        x1 - 1,
        y0 + title_height,
        t.titlebar_edge,
    );
    g.fill(x0 + 1, y0 + title_height, x1 - 1, y1 - 1, t.window);
}

pub fn ink(g: &mut dyn Gfx, s: &str, x: i32, y: i32, color: Argb) {
    g.text(s, x, y + 1, theme().letterpress);
    g.text(s, x, y, color);
}

pub fn heading(g: &mut dyn Gfx, s: &str, x: i32, y: i32, color: Argb) -> i32 {
    let caps = s.to_uppercase();
    g.title(&caps, x, y + 1, theme().letterpress);
    g.title(&caps, x, y, color)
}

pub fn heading_width(g: &mut dyn Gfx, s: &str) -> i32 {
    g.title_width(&s.to_uppercase())
}

pub fn ellipsize(g: &mut dyn Gfx, text: &str, width: i32) -> String {
    if g.text_width(text) <= width {
        return text.into();
    }
    let dots = "...";
    let mut keep = text.chars().count();
    while keep > 0 {
        let head: String = text.chars().take(keep).collect();
        if g.text_width(&head) + g.text_width(dots) <= width {
            return head + dots;
        }
        keep -= 1;
    }
    dots.into()
}

pub fn button(
    g: &mut dyn Gfx,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    label: &str,
    primary: bool,
    hot: bool,
    pressed: bool,
    active: bool,
) {
    let t = theme();
    let b = if primary { t.accent } else { t.light };
    let face = if !active {
        if primary { t.face_off_main } else { t.face_off }
    } else {
        match (hot, primary) {
            (true, true) => Theme::FACE_HOT_MAIN,
            (true, false) => t.j50,
            (false, _) => b.face,
        }
    };
    bevel(
        g,
        x,
        y,
        x + w,
        y + h,
        b.with_face(face),
        2,
        pressed && active,
    );
    let ink_color = if !active {
        t.ink_off
    } else if primary {
        Theme::INK_ON_ACCENT
    } else {
        t.ink_1
    };
    let shown = ellipsize(g, label, w - 8);
    let top = (if pressed && active { y + 2 } else { y }) + 1;
    let bottom = y + h - 1 - if pressed && active { 0 } else { 2 };
    let ty = top + (bottom - top - 8) / 2;
    let tx = x + (w - g.text_width(&shown)) / 2;
    ink(g, &shown, tx, ty, ink_color);
}

pub fn toggle(g: &mut dyn Gfx, x: i32, y: i32, on: bool, hot: bool, active: bool) {
    let t = theme();
    let ty = y + 16 - 14;
    let th = 14;
    let right = x + 30;
    let knob_x = if on { right - 16 } else { x };
    let kx1 = knob_x + 16;
    let edge = t.edge;
    g.fill(x, ty, knob_x, ty + 1, edge);
    g.fill(kx1, ty, right, ty + 1, edge);
    g.fill(x, ty + th - 1, knob_x, ty + th, edge);
    g.fill(kx1, ty + th - 1, right, ty + th, edge);
    if knob_x > x {
        g.fill(x, ty + 1, x + 1, ty + th - 1, edge);
    }
    if kx1 < right {
        g.fill(right - 1, ty + 1, right, ty + th - 1, edge);
    }
    if on {
        let (top, body) = if active {
            (c(-4_479_243), c(-6_782_229))
        } else {
            (t.slider_top, t.slider)
        };
        g.fill(x + 1, ty + 1, knob_x, ty + 2, top);
        g.fill(x + 1, ty + 2, knob_x, ty + th - 1, body);
        g.fill(x + 7, ty + 4, x + 8, ty + 10, Theme::INK_ON_ACCENT);
    } else {
        g.fill(kx1, ty + 1, right - 1, ty + th - 1, t.off_fill);
        let ox = x + 20;
        let color = t.ink_2;
        g.fill(ox + 1, ty + 4, ox + 4, ty + 5, color);
        g.fill(ox + 1, ty + 9, ox + 4, ty + 10, color);
        g.fill(ox, ty + 5, ox + 1, ty + 9, color);
        g.fill(ox + 4, ty + 5, ox + 5, ty + 9, color);
    }
    let face = if hot { t.knob_hot } else { t.knob };
    bevel(
        g,
        knob_x,
        y,
        kx1,
        y + 16,
        t.knob_bevel.with_face(face),
        2,
        false,
    );
}

pub fn slider(
    g: &mut dyn Gfx,
    x0: i32,
    x1: i32,
    ty: i32,
    value: f32,
    origin: f32,
    default_value: f32,
    hot: bool,
    dragging: bool,
) {
    let t = theme();
    outline(g, x0, ty, x1, ty + 6, t.edge);
    let span = (x1 - x0 - 10).max(1) as f32;
    let center = x0 as f32 + 5.0 + value * span;
    let start = if origin < 0.0 {
        x0 as f32 + 1.0
    } else {
        x0 as f32 + 5.0 + origin * span
    };
    let i0 = x0 + 1;
    let i1 = x1 - 1;
    let f0 = clamp_span(round(start.min(center)), i0, i1);
    let f1 = clamp_span(round(start.max(center)), i0, i1);
    track(g, i0, f0, ty, t.track_top, t.track);
    track(g, f0, f1, ty, c(-4_479_243), c(-6_782_229));
    track(g, f1, i1, ty, t.track_top, t.track);
    if (0.0..=1.0).contains(&default_value) {
        let dx = round(x0 as f32 + 5.0 + default_value * span);
        g.fill(dx, ty - 4, dx + 1, ty - 1, c(-9_485_385));
    }
    let kx = round(center - 5.0);
    let ky = ty + 3 - 6;
    if dragging {
        outline(
            g,
            kx - 1,
            ky + 2 - 1,
            kx + 10 + 1,
            ky + 12 + 1,
            c(-4_479_243),
        );
    }
    let face = if !hot && !dragging {
        t.knob
    } else {
        t.knob_hot
    };
    bevel(
        g,
        kx,
        ky,
        kx + 10,
        ky + 12,
        t.knob_bevel.with_face(face),
        2,
        dragging,
    );
}

fn clamp_span(value: i32, min: i32, max: i32) -> i32 {
    value.clamp(min, max.min(i32::MAX))
}

fn track(g: &mut dyn Gfx, a: i32, b: i32, ty: i32, top: Argb, face: Argb) {
    if b > a {
        g.fill(a, ty + 1, b, ty + 2, top);
        g.fill(a, ty + 2, b, ty + 6 - 1, face);
    }
}

pub fn well(g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, y1: i32, fill: Argb, focused: bool) {
    let t = theme();
    let edge = if focused { c(-9_485_385) } else { t.well_edge };
    outline(g, x0, y0, x1, y1, edge);
    g.fill(x0 + 1, y0 + 1, x1 - 1, y0 + 2, fill.darken(0.06));
    g.fill(x0 + 1, y0 + 2, x1 - 1, y1 - 1, fill);
}

pub fn card(g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, y1: i32) {
    let t = theme();
    outline(g, x0, y0, x1, y1, t.card_edge);
    g.fill(x0 + 1, y0 + 1, x1 - 1, y1 - 1, t.card);
}

pub fn checker(g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, y1: i32, cell: i32) {
    g.fill(x0, y0, x1, y1, Argb::WHITE);
    let mut y = y0;
    while y < y1 {
        let offset = if (y - y0) / cell % 2 == 0 { cell } else { 0 };
        let mut x = x0 + offset;
        while x < x1 {
            g.fill(x, y, (x + cell).min(x1), (y + cell).min(y1), CHECKER);
            x += cell * 2;
        }
        y += cell;
    }
}

pub fn gradient_bar(g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, y1: i32, gradient: &Gradient) {
    checker(g, x0, y0, x1, y1, 3);
    let w = (x1 - x0).max(1);
    for x in x0..x1 {
        let t = (x - x0) as f32 + 0.5;
        g.fill(x, y0, x + 1, y1, gradient.sample(t / w as f32));
    }
}

pub fn swatch(g: &mut dyn Gfx, x0: i32, y0: i32, x1: i32, y1: i32, color: Argb, hot: bool) {
    let t = theme();
    let edge = if hot { c(-9_485_385) } else { t.edge };
    outline(g, x0, y0, x1, y1, edge);
    checker(g, x0 + 1, y0 + 1, x1 - 1, y1 - 1, 3);
    g.fill(x0 + 1, y0 + 1, x1 - 1, y1 - 1, color);
}

pub fn arrow_down(g: &mut dyn Gfx, x: i32, y: i32, color: Argb) {
    g.fill(x, y, x + 5, y + 1, color);
    g.fill(x + 1, y + 1, x + 4, y + 2, color);
    g.fill(x + 2, y + 2, x + 3, y + 3, color);
}

pub fn arrow_up(g: &mut dyn Gfx, x: i32, y: i32, color: Argb) {
    g.fill(x + 2, y, x + 3, y + 1, color);
    g.fill(x + 1, y + 1, x + 4, y + 2, color);
    g.fill(x, y + 2, x + 5, y + 3, color);
}

pub fn arrow_right(g: &mut dyn Gfx, x: i32, y: i32, color: Argb) {
    g.fill(x, y, x + 1, y + 5, color);
    g.fill(x + 1, y + 1, x + 2, y + 4, color);
    g.fill(x + 2, y + 2, x + 3, y + 3, color);
}

pub fn cross(g: &mut dyn Gfx, x: i32, y: i32, color: Argb) {
    for i in 0..7 {
        g.fill(x + i, y + i, x + i + 1, y + i + 1, color);
        g.fill(x + 6 - i, y + i, x + 7 - i, y + i + 1, color);
    }
}

pub fn plus(g: &mut dyn Gfx, x: i32, y: i32, color: Argb) {
    g.fill(x + 3, y, x + 4, y + 7, color);
    g.fill(x, y + 3, x + 7, y + 4, color);
}

#[cfg(test)]
mod tests {
    use super::super::test_gfx::TestGfx;
    use super::*;

    #[test]
    fn outlines_keep_a_one_pixel_frame_and_degenerate_boxes_fill() {
        let mut g = TestGfx::new(100, 100);
        outline(&mut g, 10, 10, 30, 25, Argb::WHITE);
        assert!(g.painted(10, 10) && g.painted(29, 24));
        assert!(!g.painted(20, 17), "the inside stays clear");
        let mut flat = TestGfx::new(100, 100);
        outline(&mut flat, 5, 5, 6, 6, Argb::WHITE);
        assert!(flat.painted(5, 5), "a box too thin for a frame is filled");
    }

    #[test]
    fn ellipsizing_drops_characters_until_it_fits() {
        let mut g = TestGfx::new(200, 200);
        assert_eq!(ellipsize(&mut g, "short", 60), "short");
        let cut = ellipsize(&mut g, "a much longer label", 60);
        assert!(cut.ends_with("..."));
        assert!(g.text_width(&cut) <= 60);
    }

    #[test]
    fn a_pressed_button_moves_its_label_down_by_its_lip() {
        let mut g = TestGfx::new(200, 200);
        button(&mut g, 10, 10, 80, 20, "Save", true, false, false, true);
        let relaxed = g.text_y("Save");
        let mut pressed = TestGfx::new(200, 200);
        button(
            &mut pressed,
            10,
            10,
            80,
            20,
            "Save",
            true,
            false,
            true,
            true,
        );
        assert_eq!(pressed.text_y("Save") - relaxed, 2);
    }
}
