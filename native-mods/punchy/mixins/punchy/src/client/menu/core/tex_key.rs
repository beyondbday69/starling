//! Port of `punchy.client.menu.core.TexKey`: a texture key — the
//! texture path plus the UV region to draw.

use super::rect::Rect;

/// A texture + region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TexKey {
    pub texture: String,
    pub region: Option<Rect>,
}

impl TexKey {
    pub fn whole(texture: &str) -> Self {
        Self {
            texture: texture.to_string(),
            region: None,
        }
    }
}
