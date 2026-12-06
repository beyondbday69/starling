//! Port of `punchy.client.menu.core.RecordingGfx`: a `Gfx` that
//! records its calls (Java uses it for the menu's QA/screenshot
//! checks; the port's tests use it the same way).

use super::gfx::Gfx;
use super::rect::Rect;

/// One recorded draw call.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawCall {
    Fill(Rect, u32),
    Outline(Rect, u32),
    Text(i32, i32, String, u32, bool),
    Texture(Rect, String),
    ClipPush(Rect),
    ClipPop,
}

/// A recording drawing surface.
#[derive(Clone, Debug, Default)]
pub struct RecordingGfx {
    pub calls: Vec<DrawCall>,
    /// Character width of the recording font (Java's QA font is 6px).
    pub char_width: i32,
}

impl RecordingGfx {
    pub fn new() -> Self {
        Self {
            calls: Vec::new(),
            char_width: 6,
        }
    }

    pub fn texts(&self) -> Vec<&str> {
        self.calls
            .iter()
            .filter_map(|c| match c {
                DrawCall::Text(_, _, t, _, _) => Some(t.as_str()),
                _ => None,
            })
            .collect()
    }
}

impl Gfx for RecordingGfx {
    fn fill(&mut self, rect: Rect, argb: u32) {
        self.calls.push(DrawCall::Fill(rect, argb));
    }
    fn outline(&mut self, rect: Rect, argb: u32) {
        self.calls.push(DrawCall::Outline(rect, argb));
    }
    fn text(&mut self, x: i32, y: i32, text: &str, argb: u32, shadow: bool) {
        self.calls
            .push(DrawCall::Text(x, y, text.to_string(), argb, shadow));
    }
    fn text_width(&self, text: &str) -> i32 {
        text.chars().count() as i32 * self.char_width
    }
    fn texture(&mut self, rect: Rect, texture: &str) {
        self.calls
            .push(DrawCall::Texture(rect, texture.to_string()));
    }
    fn clip_push(&mut self, rect: Rect) {
        self.calls.push(DrawCall::ClipPush(rect));
    }
    fn clip_pop(&mut self) {
        self.calls.push(DrawCall::ClipPop);
    }
}
