//! Port of `punchy.client.menu.core.showcase.SpanRaster`: a
//! horizontal span of pixels.

//! One horizontal span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub y: i32,
    pub x0: i32,
    pub x1: i32,
    pub argb: u32,
}

/// Rasterise spans into a `Gfx` surface.
pub fn draw(spans: &[Span], gfx: &mut dyn crate::client::menu::core::gfx::Gfx) {
    for span in spans {
        gfx.fill(
            crate::client::menu::core::rect::Rect::new(span.x0, span.y, span.x1 - span.x0, 1),
            span.argb,
        );
    }
}
