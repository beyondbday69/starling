use std::{fs, path::Path, sync::Arc};

use super::super::{
    color::{Argb, Gradient},
    config::{
        AutoSettings, ConfigIo, FamilyOverride, JacarandaConfig, PresetLayer, PresetParts,
        PresetScope,
    },
    style::{ColorAnimation, Emitter, OutlineMode, Style},
};
use super::*;

struct Facts<'a> {
    id: &'a str,
    tags: &'a [&'a str],
    applied: &'a EnchantmentLevels,
    stored: &'a EnchantmentLevels,
    enchanted: bool,
    foil: bool,
    rarity: i32,
    texture: u32,
    rune: u32,
}

impl<'a> Facts<'a> {
    fn item(id: &'a str) -> Self {
        Self {
            id,
            tags: &[],
            applied: &[],
            stored: &[],
            enchanted: false,
            foil: false,
            rarity: COMMON,
            texture: 0,
            rune: 0,
        }
    }
}

impl ItemFacts for Facts<'_> {
    fn id(&self) -> &str {
        self.id
    }
    fn has_tag(&self, id: &str) -> bool {
        self.tags.contains(&id)
    }
    fn enchanted(&self) -> bool {
        self.enchanted
    }
    fn glint(&self) -> bool {
        self.foil
    }
    fn rarity(&self) -> i32 {
        self.rarity
    }
    fn palette_color(&self) -> u32 {
        self.texture
    }
    fn glint_color(&self) -> u32 {
        self.rune
    }
    fn enchantment_key(&self) -> Option<EnchantmentKey<&EnchantmentLevels>> {
        Some(EnchantmentKey {
            applied: self.applied,
            stored: self.stored,
        })
    }
    fn enchantment_level(&self, id: &str) -> i32 {
        self.applied
            .iter()
            .chain(self.stored)
            .find(|(name, _)| &**name == id)
            .map_or(0, |(_, level)| *level as i32)
    }
}

fn quiet_config() -> JacarandaConfig {
    let mut config = JacarandaConfig::defaults();
    config.auto.rare_items = false;
    config.enchanted_look = looks::NONE.into();
    config
}

fn rule(kind: TargetKind, target: &str, look: &str) -> Rule {
    Rule {
        kind,
        target: target.into(),
        look: look.into(),
        ..Rule::default()
    }
}

#[test]
fn tags_groups_and_conditions_distinguish_real_enchantments_from_foil() {
    let mut config = quiet_config();
    config.groups.insert(
        "kit".into(),
        Group {
            items: vec!["stick".into(), "village:scarf".into()],
            tags: vec!["#c:minerals".into()],
            ..Group::default()
        },
    );
    config.rules = vec![
        rule(TargetKind::Any, "", "minimal"),
        rule(TargetKind::Mod, "village", "radiant"),
        rule(TargetKind::Group, "kit", "frost"),
        Rule {
            when: Condition::Enchanted,
            ..rule(TargetKind::Tag, " #c:minerals ", "arcane")
        },
        Rule {
            when: Condition::Glint,
            ..rule(TargetKind::Tag, "#c:minerals", "prism")
        },
    ];
    let mut resolver = Resolver::new(config);
    assert_eq!(
        resolver.choose(&Facts::item("minecraft:stick")).look_id(),
        "minimal"
    );
    assert_eq!(
        resolver.choose(&Facts::item("village:hat")).look_id(),
        "radiant"
    );
    assert_eq!(
        resolver.choose(&Facts::item("village:scarf")).look_id(),
        "frost"
    );
    let mut gem = Facts {
        tags: &["c:minerals"],
        foil: true,
        ..Facts::item("village:gem")
    };
    assert_eq!(resolver.choose(&gem).look_id(), "prism");
    gem.enchanted = true;
    assert_eq!(resolver.choose(&gem).look_id(), "arcane");
    gem.rarity = RARE;
    assert!(Condition::RareUp.test(&gem));
    assert!(Condition::UncommonUp.test(&gem));
    assert!(!Condition::Epic.test(&gem));
    assert!(!Condition::NotEnchanted.test(&gem));
}

#[test]
fn enchantment_specificity_outranks_item_rules_and_keeps_equal_rules_in_order() {
    let mut config = quiet_config();
    let enchant = |look| rule(TargetKind::Enchantment, " sharpness ", look);
    config.rules = vec![
        rule(TargetKind::Item, "diamond_sword", "minimal"),
        enchant("arcane"),
        Rule {
            tags: vec!["#minecraft:swords".into()],
            level_min: 5,
            level_max: 5,
            ..enchant("radiant")
        },
        Rule {
            items: vec!["diamond_sword".into()],
            level_min: 3,
            level_max: 5,
            ..enchant("frost")
        },
        Rule {
            items: vec!["minecraft:diamond_sword".into()],
            level_min: 3,
            level_max: 5,
            ..enchant("prism")
        },
        Rule {
            enabled: false,
            items: vec!["diamond_sword".into()],
            level_min: 5,
            level_max: 5,
            ..enchant("bedrock")
        },
    ];
    let mut resolver = Resolver::new(config);
    for (level, selected) in [(5, "frost"), (2, "arcane"), (6, "arcane"), (0, "minimal")] {
        let applied = [(Arc::from("minecraft:sharpness"), level)];
        let choice = resolver.choose(&Facts {
            applied: if level == 0 { &[] } else { &applied },
            tags: &["minecraft:swords"],
            enchanted: level > 0,
            ..Facts::item("minecraft:diamond_sword")
        });
        assert_eq!(choice.source, Source::Rule);
        assert_eq!(choice.look_id(), selected);
    }
    let mut edited = resolver.config().clone();
    edited.rules[5].enabled = true;
    resolver.set_config(edited);
    let applied = [(Arc::from("minecraft:sharpness"), 5)];
    let choice = resolver.choose(&Facts {
        applied: &applied,
        enchanted: true,
        tags: &["minecraft:swords"],
        ..Facts::item("minecraft:diamond_sword")
    });
    assert_eq!(choice.rule_index, Some(5));
    assert_eq!(choice.look_id(), "bedrock");
}

#[test]
fn global_fallbacks_keep_their_original_precedence() {
    let mut config = JacarandaConfig::defaults();
    config.auto.families = true;
    let mut resolver = Resolver::new(config);
    let foil_only = Facts {
        foil: true,
        rarity: RARE,
        ..Facts::item("minecraft:diamond")
    };
    assert_eq!(resolver.choose(&foil_only).source, Source::Rare);
    let enchanted = Facts {
        enchanted: true,
        ..foil_only
    };
    assert_eq!(resolver.choose(&enchanted).source, Source::Enchanted);
    let mut config = resolver.config().clone();
    config.auto.smart_enchanted = true;
    config.only_real_enchantments = true;
    config.auto.rare_items = false;
    resolver.set_config(config);
    assert_eq!(resolver.choose(&foil_only).source, Source::Family);
    assert_eq!(resolver.choose(&enchanted).source, Source::EnchantedColors);
    let mut config = resolver.config().clone();
    config.only_real_enchantments = false;
    config.auto.smart_enchanted = false;
    resolver.set_config(config);
    assert_eq!(
        resolver
            .choose(&Facts {
                foil: true,
                ..Facts::item("mod:plain")
            })
            .source,
        Source::Enchanted
    );
    assert!(resolver.choose(&Facts::item("mod:plain")).look.is_none());
}

#[test]
fn explicit_none_stops_a_fallback_and_item_colors_keep_the_named_look_id() {
    let mut config = JacarandaConfig::defaults();
    config.rules = vec![
        rule(TargetKind::Item, "beacon", "none"),
        Rule {
            item_colors: true,
            ..rule(TargetKind::Item, "diamond", "radiant")
        },
        rule(TargetKind::Item, "shield", "missing"),
        rule(TargetKind::Item, "emerald", "auto"),
    ];
    let mut resolver = Resolver::new(config);
    assert!(
        resolver
            .choose(&Facts {
                rarity: RARE,
                ..Facts::item("minecraft:beacon")
            })
            .look
            .is_none()
    );
    let painted = resolver.choose(&Facts::item("minecraft:diamond"));
    assert_eq!(painted.look_id(), "radiant");
    let look = painted.look.unwrap();
    assert_eq!(look.outline.width, 0.5);
    assert_eq!(look.glow.colors.first(), Argb(0xffa8_fffb));
    let missing = resolver.choose(&Facts::item("minecraft:shield"));
    assert_eq!(missing.look_id(), "jacaranda");
    assert_eq!(missing.reason.missing_look.as_deref(), Some("missing"));
    assert_eq!(
        resolver.choose(&Facts::item("minecraft:emerald")).look_id(),
        "auto"
    );
}

#[test]
fn family_words_start_at_boundaries_and_overrides_only_replace_the_requested_colors() {
    let mut settings = AutoSettings::default();
    let golden = Facts {
        tags: &["c:gems/diamond"],
        ..Facts::item("sample:tools/GOLDEN_blade")
    };
    let base = looks::auto_base();
    let (look, family) = AutoStyler::look_for(&golden, &base, &settings);
    assert!(matches!(family, Palette::Family(family) if family.id == "gold"));
    assert_eq!(look.outline.colors.last(), Argb(0xfff2_a81e));
    settings.family_overrides.insert(
        "gold".into(),
        FamilyOverride {
            enabled: false,
            ..FamilyOverride::default()
        },
    );
    settings.family_overrides.insert(
        "diamond".into(),
        FamilyOverride {
            outline: Some(Gradient::solid(Argb(0xff11_2233))),
            ..FamilyOverride::default()
        },
    );
    let (look, family) = AutoStyler::look_for(&golden, &base, &settings);
    assert!(matches!(family, Palette::Family(family) if family.id == "diamond"));
    assert_eq!(look.outline.colors.first(), Argb(0xff11_2233));
    assert_eq!(look.glow.colors.last(), Argb(0xff27_b6c9));
    assert!(
        !Family::by_id("frost")
            .unwrap()
            .matches(&Facts::item("minecraft:justice"))
    );
    assert!(
        Family::by_id("star")
            .unwrap()
            .matches(&Facts::item("minecraft:end_crystal"))
    );
}

#[test]
fn rune_palettes_override_family_and_propagate_to_other_effects() {
    let mut base = Style::default();
    base.outline.mode = OutlineMode::Solid;
    base.particles.emitters.push(Emitter::default());
    let mut facts = Facts {
        rune: GLINT_RAINBOW,
        ..Facts::item("minecraft:diamond")
    };
    let settings = AutoSettings::default();
    let (look, palette) = AutoStyler::look_for(&facts, &base, &settings);
    assert!(matches!(palette, Palette::RainbowGlint));
    assert!(look.outline.colors.is_solid());
    assert_eq!(look.outline.colors.first(), Argb(0xff7b_ff8a));
    assert_eq!(look.outline.animation, ColorAnimation::Rainbow);
    assert_eq!(look.halo.colors.first(), Argb(0xffff_c2c2));
    assert_eq!(look.particles.emitters[0].colors.last(), Argb(0x009a_d8ff));
    assert!(look.light.match_look);
    facts.rune = 0xff00_ff00;
    let (look, palette) = AutoStyler::look_for(&facts, &look, &settings);
    assert!(matches!(palette, Palette::Glint));
    assert_eq!(look.outline.animation, ColorAnimation::Shimmer);
    assert_eq!(look.outline.colors.first(), Argb(0xff26_ff26));
}

#[test]
fn a_learned_texture_palette_replaces_a_cached_default_without_reloading_rules() {
    let mut config = quiet_config();
    config.rules.push(rule(TargetKind::Any, "", "auto"));
    let mut resolver = Resolver::new(config);
    let mut facts = Facts::item("sample:plain");
    let default = resolver.look_for(&facts).unwrap();
    facts.texture = 0xff00_ff00;
    let learned = resolver.look_for(&facts).unwrap();
    assert_ne!(default.outline.colors, learned.outline.colors);
    assert_eq!(learned.glow.colors.first(), Argb(0xff59_ff59));
    assert!(Arc::ptr_eq(&learned, &resolver.look_for(&facts).unwrap()));
    let mut config = resolver.config().clone();
    config.auto.texture_palette = false;
    resolver.set_config(config);
    assert_eq!(
        resolver.look_for(&facts).unwrap().outline.colors,
        default.outline.colors
    );
}

fn write_preset(dir: &Path, file: &str, config: &JacarandaConfig) {
    fs::write(dir.join(file), ConfigIo::to_json(config).unwrap()).unwrap();
}

#[test]
fn preset_layers_compose_top_first_by_scope_and_do_not_recurse() {
    let dir = tempfile::tempdir().unwrap();
    let mut lower = quiet_config();
    lower.rules.push(rule(TargetKind::Any, "", "radiant"));
    write_preset(dir.path(), "z_Lower.JSON", &lower);
    let mut top = quiet_config();
    top.rules.push(rule(TargetKind::Any, "", "arcane"));
    top.presets.push(PresetLayer::new("z_Lower.JSON"));
    write_preset(dir.path(), "A_Top.txt", &top);
    fs::write(dir.path().join("not-a-preset.png"), b"").unwrap();
    fs::create_dir(dir.path().join("folder.json")).unwrap();
    let mut config = quiet_config();
    config.presets = vec![
        PresetLayer {
            scope: PresetScope::Swords,
            parts: PresetParts::Light,
            ..PresetLayer::new("A_Top.txt")
        },
        PresetLayer::new("z_Lower.JSON"),
    ];
    let mut resolver = Resolver::new(config).with_presets(Presets::new(dir.path()));
    assert_eq!(
        resolver.presets().unwrap().files(),
        ["A_Top.txt", "z_Lower.JSON"]
    );
    let sword = resolver.choose(&Facts::item("minecraft:diamond_sword"));
    assert_eq!(sword.source, Source::Preset);
    assert_eq!(sword.look_id(), "arcane");
    assert_eq!(sword.reason.preset.as_deref(), Some("A_Top"));
    let sword = sword.look.unwrap();
    assert_eq!(sword.outline.width, 0.5, "lower outline");
    assert_eq!(sword.light.level, 9, "top light, not its nested preset's");
    let axe = resolver.choose(&Facts::item("minecraft:diamond_axe"));
    assert_eq!(axe.look.unwrap().light.level, 11, "top scope excludes axes");
}

#[test]
fn preset_rules_do_not_share_choices_between_different_enchantment_levels() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = quiet_config();
    config.presets.push(PresetLayer::new("levels.json"));
    let mut resolver = Resolver::new(config).with_presets(Presets::new(dir.path()));
    let level = [(Arc::from("minecraft:sharpness"), 5)];
    let five = Facts {
        applied: &level,
        enchanted: true,
        ..Facts::item("minecraft:diamond_sword")
    };
    assert!(resolver.choose(&five).look.is_none(), "missing file");
    let mut preset = quiet_config();
    preset.rules.push(Rule {
        level_min: 5,
        ..rule(TargetKind::Enchantment, "sharpness", "radiant")
    });
    write_preset(dir.path(), "levels.json", &preset);
    assert!(resolver.choose(&five).look.is_none(), "cached miss");
    resolver.invalidate();
    assert_eq!(resolver.choose(&five).look_id(), "radiant");
    let level = [(Arc::from("minecraft:sharpness"), 4)];
    let four = Facts {
        applied: &level,
        ..five
    };
    assert!(resolver.choose(&four).look.is_none());
}

#[test]
fn preset_paths_must_stay_under_the_presets_directory() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("presets");
    fs::create_dir(&nested).unwrap();
    write_preset(dir.path(), "outside.json", &quiet_config());
    write_preset(&nested, "inside.json", &quiet_config());
    let mut presets = Presets::new(&nested);
    assert!(presets.readable("./inside.json"));
    assert!(!presets.readable("../outside.json"));
    assert!(!presets.readable(dir.path().join("outside.json").to_str().unwrap()));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.path().join("outside.json"), nested.join("alias.txt"))
            .unwrap();
        assert_eq!(presets.files(), ["inside.json"]);
        assert!(!presets.readable("alias.txt"));
    }
}
