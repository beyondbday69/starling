//! Port of `punchy.client.menu.core.showcase.FlatSurface`: the
//! flat (2D-projected) drawing surface the preview rasterises to.

use super::span_raster::Span;

/// A flat surface: a list of spans to fill.
#[derive(Clone, Debug, Default)]
pub struct FlatSurface {
    pub spans: Vec<Span>,
}

impl FlatSurface {
    pub fn quad(&mut self, x: i32, y: i32, w: i32, h: i32, argb: u32) {
        for row in 0..h {
            self.spans.push(Span {
                y: y + row,
                x0: x,
                x1: x + w,
                argb,
            });
        }
    }
}
