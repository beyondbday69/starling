//! Port of `punchy.client.menu.core.showcase.AffineStrips`:
//! textured strips under an affine transform (the preview's textured
/// quads, decomposed into horizontal strips).
use crate::client::menu::core::affine2::Affine2;

/// One strip of a transformed quad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub y: i32,
    pub x0: f32,
    pub x1: f32,
}

/// Decompose a unit quad under `transform` into `rows` strips.
pub fn strips(transform: &Affine2, rows: usize) -> Vec<Strip> {
    let mut out = Vec::new();
    for i in 0..rows {
        let v = i as f32 / rows.max(1) as f32;
        let (lx, ly) = transform.apply(0.0, v);
        let (rx, _) = transform.apply(1.0, v);
        out.push(Strip {
            y: ly as i32,
            x0: lx,
            x1: rx,
        });
    }
    out
}
