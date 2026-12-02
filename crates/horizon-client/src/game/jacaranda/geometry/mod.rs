//! CPU capture, silhouette textures and packed vertices for Jacaranda's render passes.

pub mod fast_vertices;
mod quad_pixels;
mod quad_set;
mod silhouettes;
mod sprite;

pub use quad_pixels::QuadPixels;
pub use quad_set::{
    AtlasKind, Faces, ItemFoil, LayerDecision, LayerOptions, PackOutlines, QuadCapture,
    QuadMaterial, QuadSet, QuadSheet, RestyleOptions, RestyledQuad, RestyledQuads, Restyling,
    inside_out_cuboid,
};
pub use silhouettes::{ATLAS_SIZE, AtlasPixels, Cell, PictureId, Silhouettes, vivid_color};
pub use sprite::{RgbaImage, SpriteId, SpritePixels, SpriteSource, sprite_local_uv};
