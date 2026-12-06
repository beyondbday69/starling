//! Port of `punchy.client.menu.core.MarkPainter`: paints the small
//! state marks (check, cross, dot) used by toggles and lists.

use super::gfx::Gfx;
use super::rect::Rect;

/// Paint a check mark in `rect` (two strokes, as fills).
pub fn check(gfx: &mut dyn Gfx, rect: Rect, argb: u32) {
    let mid_y = rect.y + rect.h / 2;
    gfx.fill(Rect::new(rect.x + 2, mid_y, rect.w / 3, 2), argb);
    gfx.fill(
        Rect::new(rect.x + rect.w / 3, rect.y + 2, 2, rect.h - 4),
        argb,
    );
}

/// Paint a cross in `rect`.
pub fn cross(gfx: &mut dyn Gfx, rect: Rect, argb: u32) {
    gfx.fill(
        Rect::new(rect.x + 2, rect.y + rect.h / 2 - 1, rect.w - 4, 2),
        argb,
    );
    gfx.fill(
        Rect::new(rect.x + rect.w / 2 - 1, rect.y + 2, 2, rect.h - 4),
        argb,
    );
}

/// Paint a filled dot in `rect`.
pub fn dot(gfx: &mut dyn Gfx, rect: Rect, argb: u32) {
    gfx.fill(rect.inset(rect.w / 3), argb);
}
