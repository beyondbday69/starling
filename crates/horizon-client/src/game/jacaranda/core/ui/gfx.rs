//! What the screen needs from whichever surface draws it.

use super::super::{color::Argb, fx::HaloKey};
use super::preview::Preview;

/// The drawing surface. A resource-pack screen, the in-game overlay or a test
/// double all answer the same questions.
pub trait Gfx {
    fn screen_width(&mut self) -> i32;
    fn screen_height(&mut self) -> i32;
    fn fill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Argb);
    fn gradient_v(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, top: Argb, bottom: Argb);
    /// Draws a label and answers its width in pixels.
    fn text(&mut self, s: &str, x: i32, y: i32, color: Argb) -> i32;
    fn text_width(&mut self, s: &str) -> i32;

    fn title(&mut self, s: &str, x: i32, y: i32, argb: Argb) -> i32 {
        self.text(s, x, y, argb)
    }

    fn title_width(&mut self, s: &str) -> i32 {
        self.text_width(s)
    }

    fn logo(&mut self, _x: i32, _y: i32, _size: i32) {}

    fn line_height(&mut self) -> i32 {
        9
    }

    fn layer(&mut self, _level: i32) {}

    fn item(&mut self, id: &str, enchanted: bool, x: i32, y: i32);
    fn glyph(&mut self, codepoint: i32, x: i32, y: i32, size: i32, color: Argb);
    fn particle(&mut self, id: &str, x: i32, y: i32, size: i32, color: Argb);
    fn shape(&mut self, key: &HaloKey, x: i32, y: i32, size: i32, color: Argb);
    fn push_clip(&mut self, x0: i32, y0: i32, x1: i32, y1: i32);
    fn pop_clip(&mut self);
    fn push(&mut self, dx: i32, dy: i32);
    fn pop(&mut self);
    fn preview(&mut self, preview: &Preview, x0: i32, y0: i32, x1: i32, y1: i32);
    fn millis(&mut self) -> i64;
}
