//! Port of `punchy.client.bedrockitems.PlainTextures`: the plain
//! (flat, non-geometry) texture path for Bedrock items — items
//! whose definition has a texture but no geometry render as the
//! vanilla flat item with the definition's texture, and items with
//! neither stay fully vanilla. This module is the decision and the
//! texture-name normalisation (`punchycake:item/x` short form →
//! the pack path the atlas uses).

/// How an item with a definition renders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureMode {
    /// Geometry model (the definition has a `geo`).
    Model,
    /// Flat item with the definition's texture.
    Plain,
    /// No definition texture either: untouched vanilla.
    Vanilla,
}

/// The render mode for a definition's geo/texture pair.
pub fn texture_mode(geo: &str, texture: &str) -> TextureMode {
    if !geo.is_empty() {
        TextureMode::Model
    } else if !texture.is_empty() {
        TextureMode::Plain
    } else {
        TextureMode::Vanilla
    }
}

/// Normalise a definition texture reference to the atlas path:
/// `punchycake:item/punchy_gift` → `punchycake:textures/item/punchy_gift`
/// (a reference already carrying `textures/` or a `.png` suffix is
/// left as the pack wrote it, minus the suffix).
pub fn atlas_path(texture: &str) -> String {
    let texture = texture.strip_suffix(".png").unwrap_or(texture);
    if texture.contains(":textures/") || texture.starts_with("textures/") {
        return texture.to_string();
    }
    match texture.split_once(':') {
        Some((namespace, path)) => format!("{namespace}:textures/{path}"),
        None => format!("textures/{texture}"),
    }
}
