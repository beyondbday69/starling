//! Port of `punchy.client.glow.GlowFaces`: which faces of a
//! model take the glow pass — a face glows when its texture is
//! a glow texture (the `_e` emissive companion in Java's packs)
//! or its item/texture pair resolves to fullbright shading.

use super::glow_rules::GlowRules;

/// Whether one face (by its texture) takes the glow pass for
/// an item.
pub fn face_glows(rules: &GlowRules, item_id: &str, texture: &str) -> bool {
    if is_emissive_texture(texture) {
        return true;
    }
    rules.shading(item_id, texture).fullbright
}

/// An emissive companion texture: `<name>_e.png`.
pub fn is_emissive_texture(texture: &str) -> bool {
    let path = texture.strip_suffix(".png").unwrap_or(texture);
    path.rsplit('/').next().unwrap_or(path).ends_with("_e")
}

/// The emissive companion of a base texture, if the naming
/// convention applies.
pub fn emissive_companion(texture: &str) -> String {
    if texture.ends_with(".png") {
        format!("{}_e.png", &texture[..texture.len() - 4])
    } else {
        format!("{texture}_e")
    }
}
