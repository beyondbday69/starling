//! Port of `punchy.client.fixes.PackFiles`: finding Punchy
//! files inside resource packs — a pack contributes when it
//! carries the `assets/punchy/` namespace; the helpers list a
//! pack root's Punchy files in the categories the loaders read
//! (animations, geo, definitions, glow rules).

/// The Punchy file categories inside a pack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackCategory {
    Animations,
    Geo,
    Definitions,
    GlowRules,
    Textures,
}

impl PackCategory {
    /// The category's folder inside `assets/punchy/`.
    pub fn folder(self) -> &'static str {
        match self {
            PackCategory::Animations => "animations",
            PackCategory::Geo => "geo",
            PackCategory::Definitions => "definitions",
            PackCategory::GlowRules => "glow",
            PackCategory::Textures => "textures",
        }
    }
}

/// Whether a pack-relative path is a Punchy file of a category
/// (`assets/punchy/<folder>/…`).
pub fn is_pack_file(path: &str, category: PackCategory) -> bool {
    let prefix = format!("assets/punchy/{}/", category.folder());
    path.starts_with(&prefix)
}
