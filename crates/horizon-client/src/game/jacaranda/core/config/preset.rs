use serde::{Deserialize, Serialize};

use super::super::{
    format::{choices, null_default},
    rules::ItemFacts,
    style::{GlintMode, Style, looks},
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct PresetLayer {
    #[serde(deserialize_with = "null_default")]
    pub file: String,
    pub enabled: bool,
    pub scope: PresetScope,
    pub parts: PresetParts,
}

impl Default for PresetLayer {
    fn default() -> Self {
        Self::new("")
    }
}

impl PresetLayer {
    pub fn new(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            enabled: true,
            scope: PresetScope::Everything,
            parts: PresetParts::All,
        }
    }

    pub fn name(&self) -> &str {
        match self.file.rsplit_once('.') {
            Some((name, _)) if !name.is_empty() => name,
            _ => &self.file,
        }
    }
}

choices! {
    PresetParts, All, "preset_parts";
    All => ("ALL", "all"),
    Trails => ("TRAILS", "trails"),
    Outlines => ("OUTLINES", "outlines"),
    Particles => ("PARTICLES", "particles"),
    Light => ("LIGHT", "light"),
    AllButTrails => ("ALL_BUT_TRAILS", "all_but_trails"),
}

impl PresetParts {
    /// Full presets can borrow the original look; filtered presets own a composed style.
    pub fn over<'a>(self, below: Option<&Style>, top: &'a Style) -> std::borrow::Cow<'a, Style> {
        use std::borrow::Cow;
        if self == Self::All {
            return Cow::Borrowed(top);
        }
        let top = top.copy();
        let mut out = below.map_or_else(Self::blank, Style::copy);
        match self {
            Self::All => unreachable!(),
            Self::Trails => out.trail = top.trail,
            Self::Outlines => {
                out.outline = top.outline;
                out.glow = top.glow;
                out.halo = top.halo;
                out.glint = top.glint;
            }
            Self::Particles => {
                out.particles = top.particles;
                out.glyphs = top.glyphs;
            }
            Self::Light => out.light = top.light,
            Self::AllButTrails => {
                out = Style {
                    trail: out.trail,
                    ..top
                }
            }
        }
        Cow::Owned(out)
    }

    pub fn blank() -> Style {
        let mut style = Style {
            name: "None".into(),
            ..Style::default()
        };
        style.outline.enabled = false;
        style.glow.enabled = false;
        style.glint.mode = GlintMode::FullImage;
        style
    }
}

choices! {
    PresetScope, Everything, "preset_scope";
    Everything => ("EVERYTHING", "everything"),
    Weapons => ("WEAPONS", "weapons"),
    Swords => ("SWORDS", "swords"),
    Axes => ("AXES", "axes"),
    Tools => ("TOOLS", "tools"),
    Ranged => ("RANGED", "ranged"),
    Armor => ("ARMOR", "armor"),
    Books => ("BOOKS", "books"),
}

impl PresetScope {
    pub fn covers(self, facts: &(impl ItemFacts + ?Sized)) -> bool {
        use PresetScope::*;
        let path = facts.path();
        let tagged = |tags: &[&str]| tags.iter().any(|tag| facts.has_tag(tag));
        let contains = |names: &[&str]| names.iter().any(|name| path.contains(name));
        let ends_with = |suffixes: &[&str]| suffixes.iter().any(|suffix| path.ends_with(suffix));
        let sword = || tagged(&["minecraft:swords", "c:tools/sword"]) || path.ends_with("sword");
        let axe = || {
            tagged(&["minecraft:axes", "c:tools/axe"])
                || path.ends_with("_axe") && !path.ends_with("pickaxe")
        };
        match self {
            Everything => true,
            Swords => sword(),
            Axes => axe(),
            Weapons => {
                sword()
                    || axe()
                    || tagged(&[
                        "minecraft:spears",
                        "c:tools/melee_weapon",
                        "c:tools/spear",
                        "c:tools/trident",
                        "c:tools/mace",
                    ])
                    || contains(&[
                        "trident", "mace", "spear", "dagger", "katana", "scythe", "halberd",
                        "glaive", "rapier",
                    ])
            }
            Tools => {
                axe()
                    || tagged(&[
                        "minecraft:pickaxes",
                        "minecraft:shovels",
                        "minecraft:hoes",
                        "c:tools/mining_tool",
                    ])
                    || ends_with(&["pickaxe", "shovel", "_hoe"])
                    || matches!(path, "shears" | "fishing_rod")
            }
            Ranged => {
                path == "bow"
                    || path.ends_with("_bow")
                    || contains(&["crossbow", "trident"])
                    || tagged(&["c:tools/bow", "c:tools/crossbow", "c:tools/ranged_weapon"])
            }
            Armor => {
                ends_with(&["helmet", "chestplate", "leggings", "boots"])
                    || path == "elytra"
                    || tagged(&[
                        "minecraft:trimmable_armor",
                        "minecraft:head_armor",
                        "minecraft:chest_armor",
                        "minecraft:leg_armor",
                        "minecraft:foot_armor",
                        "c:armors",
                    ])
            }
            Books => path == "enchanted_book",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Facts<'a>(&'a str, &'a [&'a str]);
    impl ItemFacts for Facts<'_> {
        fn id(&self) -> &str {
            self.0
        }
        fn has_tag(&self, id: &str) -> bool {
            self.1.contains(&id)
        }
        fn enchanted(&self) -> bool {
            false
        }
        fn glint(&self) -> bool {
            false
        }
        fn rarity(&self) -> i32 {
            0
        }
        fn palette_color(&self) -> u32 {
            0
        }
    }

    #[test]
    fn scopes_classify_modded_items_by_tags_and_paths() {
        assert!(PresetScope::Weapons.covers(&Facts("test:obsidian_scythe", &[])));
        let pick = Facts("test:iron_pickaxe", &[]);
        assert!(PresetScope::Tools.covers(&pick));
        assert!(!PresetScope::Axes.covers(&pick));
        assert!(!PresetScope::Weapons.covers(&pick));
        assert!(PresetScope::Armor.covers(&Facts("test:custom_jerkin", &["c:armors"])));
        assert!(PresetScope::Ranged.covers(&Facts("minecraft:trident", &[])));
        assert!(!PresetScope::Books.covers(&Facts("minecraft:book", &[])));
    }

    #[test]
    fn parts_layer_only_the_selected_effects() {
        let base = looks::minimal();
        let top = looks::ember();
        let trails = PresetParts::Trails.over(Some(&base), &top);
        assert_eq!(trails.outline, base.outline);
        assert_eq!(trails.trail, top.trail);
        let except_trails = PresetParts::AllButTrails.over(Some(&base), &top);
        assert_eq!(except_trails.outline, top.outline);
        assert_eq!(except_trails.trail, base.trail);
        let particles = PresetParts::Particles.over(None, &top);
        assert_eq!(particles.particles, top.particles);
        assert!(!particles.outline.enabled);
        assert_eq!(particles.glint.mode, GlintMode::FullImage);
    }
}
