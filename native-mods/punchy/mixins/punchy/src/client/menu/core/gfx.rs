//! Port of `punchy.client.menu.core.Gfx`: the menu's drawing
//! surface — the small set of primitives every painter uses. The
//! host implementation (in `client::menu::mc`) forwards these to the
//! client's HUD batch; `RecordingGfx` records them for tests.

use super::rect::Rect;

/// The menu drawing surface.
pub trait Gfx {
    fn fill(&mut self, rect: Rect, argb: u32);
    fn outline(&mut self, rect: Rect, argb: u32);
    fn text(&mut self, x: i32, y: i32, text: &str, argb: u32, shadow: bool);
    fn text_width(&self, text: &str) -> i32;
    fn texture(&mut self, rect: Rect, texture: &str);
    fn clip_push(&mut self, rect: Rect);
    fn clip_pop(&mut self);
}
