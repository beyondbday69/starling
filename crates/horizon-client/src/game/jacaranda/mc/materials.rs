//! `Materials`: which renderer material, image filter and depth the pieces of
//! an item draw with. The vanilla pipelines it stands in for are named beside
//! each choice, as `Materials` names them.

use crate::gfx::jacaranda::{Filter, Material};

/// An item's own quads, standing in for `ITEM_CUTOUT`/`ITEM_TRANSLUCENT` and
/// their glint variants (`Materials.unshaded`).
pub(in crate::game) fn item(translucent: bool, _glint: bool) -> Material {
    match (translucent, glint) {
        (true, _) => Material::BodyTranslucent,
        (false, _) => Material::Cutout,
    }
}

/// `Materials.outline`: opaque where the silhouette is, depth written so the
/// glint and edge passes test equal against it.
pub(in crate::game) fn outline(emissive: bool) -> Material {
    let _ = emissive;
    Material::Outline
}

/// `Materials.outlineEdge`: the translucent rim, no depth write.
pub(in crate::game) fn outline_edge(emissive: bool) -> Material {
    let _ = emissive;
    Material::Edge
}

/// `Materials.additive`: the glow, halo and glyph passes. A premultiplied halo
/// is `ADD_PREMULTIPLIED`, the rest `ADD_LIGHT`.
pub(in crate::game) fn additive(premultiplied: bool) -> Material {
    if premultiplied {
        Material::Premultiplied
    } else {
        Material::Add
    }
}

/// `Materials.painted`: a particle or glyph drawn with alpha blending.
pub(in crate::game) fn painted() -> Material {
    Material::Painted
}

/// `Materials.glint` and `Glints.plain`: additive, depth equal, never culled.
pub(in crate::game) fn glint() -> Material {
    Material::Glint
}

/// `Materials.shimmer`: the moving band over a retained outline.
pub(in crate::game) fn shimmer() -> Material {
    Material::Shimmer
}

/// `GuiOutlines.pipeline`: the flat GUI outline, culled, tested where the item
/// was drawn.
pub(in crate::game) fn gui_outline() -> Material {
    Material::GuiOutline
}

/// `Materials.glow` and the light passes' culled variants.
pub(in crate::game) fn additive_culled(premultiplied: bool) -> Material {
    match additive(premultiplied) {
        Material::Add => Material::AddCulled,
        other => other,
    }
}

/// `withTexture("Sampler0", texture, sampler)`: the built-in masks and the
/// item atlases keep their pixels, a loaded or generated image filters.
pub(in crate::game) fn filter(linear: bool) -> Filter {
    if linear {
        Filter::Linear
    } else {
        Filter::Nearest
    }
}

/// The enchantment glint scrolls, so it repeats.
pub(in crate::game) const GLINT_FILTER: Filter = Filter::RepeatLinear;

#[cfg(test)]
mod tests {
    use super::*;

    /// An item body keeps its depth and its cutout unless it is translucent;
    /// the glow passes write none.
    #[test]
    fn item_passes_write_depth_and_effects_do_not() {
        assert_eq!(item(false, false), Material::Cutout);
        assert_eq!(item(true, false), Material::BodyTranslucent);
        assert_eq!(item(false, true), Material::Cutout);
        assert!(Material::Outline.write_depth());
        for material in [
            outline_edge(false),
            additive(false),
            painted(),
            glint(),
            shimmer(),
            gui_outline(),
        ] {
            assert_ne!(material, Material::Cutout);
        }
        assert_eq!(additive(true), Material::Premultiplied);
        assert_eq!(additive_culled(false), Material::AddCulled);
        assert_eq!(filter(true), Filter::Linear);
        assert_eq!(filter(false), Filter::Nearest);
        assert_eq!(GLINT_FILTER, Filter::RepeatLinear);
    }
}
