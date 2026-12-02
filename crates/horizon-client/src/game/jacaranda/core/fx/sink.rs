//! An effect quad carries a material, texture identity, and optional outline
//! gradient coordinates. Sinks can draw immediately or retain and recolor it.

use super::super::color::Argb;
use super::shapes::HaloKey;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Material {
    Outline,
    OutlineGlint,
    OutlineEdge,
    Halo,
    GlowDisc,
    Glyph,
    GlyphPainted,
    Trail,
    TrailPainted,
}

impl Material {
    pub fn is_outline(self) -> bool {
        matches!(self, Self::Outline | Self::OutlineGlint | Self::OutlineEdge)
    }
}

#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub enum FxTexture {
    #[default]
    Silhouette,
    Halo(HaloKey),
    Glyph(i32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutlineTone {
    pub xy: [[f32; 2]; 4],
    pub alpha: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FxQuad {
    pub material: Material,
    pub texture: FxTexture,
    pub xyz: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
    pub colors: [Argb; 4],
    pub normal: [f32; 3],
    pub tone: Option<OutlineTone>,
}

pub trait FxSink {
    fn quad(&mut self, quad: FxQuad);
}

impl<F: FnMut(FxQuad)> FxSink for F {
    fn quad(&mut self, quad: FxQuad) {
        self(quad);
    }
}
