use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize, de::IgnoredAny};

use super::super::{
    color::{Gradient, round},
    format::{list_without_nulls, map_without_nulls, null_default},
    rules::{Group, Rule},
    style::{Style, looks},
};
use super::PresetLayer;

const PREVIEW_ITEM: &str = "minecraft:diamond_sword";
const OLD_WIDTHS: [(&str, f32); 11] = [
    (looks::DEFAULT, 1.0),
    ("radiant", 1.5),
    ("classic_glint", 1.25),
    ("bedrock", 1.0),
    ("arcane", 1.0),
    ("ember", 1.0),
    ("frost", 1.0),
    ("prism", 1.0),
    ("soft_halo", 1.0),
    ("minimal", 0.5),
    (looks::AUTO_BASE, 1.0),
];

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct JacarandaConfig {
    pub version: i32,
    pub enabled: bool,
    #[serde(deserialize_with = "map_without_nulls")]
    pub looks: IndexMap<String, Style>,
    #[serde(deserialize_with = "null_default")]
    pub enchanted_look: String,
    pub only_real_enchantments: bool,
    #[serde(deserialize_with = "list_without_nulls")]
    pub rules: Vec<Rule>,
    #[serde(deserialize_with = "map_without_nulls")]
    pub groups: IndexMap<String, Group>,
    #[serde(deserialize_with = "list_without_nulls")]
    pub styles: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub auto: AutoSettings,
    #[serde(deserialize_with = "null_default")]
    pub contexts: Contexts,
    #[serde(deserialize_with = "null_default")]
    pub performance: Performance,
    #[serde(deserialize_with = "null_default")]
    pub lights: Lights,
    #[serde(deserialize_with = "null_default")]
    pub trails: Trails,
    #[serde(deserialize_with = "null_default")]
    pub trims: TrimGlow,
    #[serde(deserialize_with = "list_without_nulls")]
    pub presets: Vec<PresetLayer>,
    #[serde(deserialize_with = "null_default")]
    pub preview_item: String,
    pub preview_enchanted: bool,
}

impl Default for JacarandaConfig {
    fn default() -> Self {
        // The on-disk object may intentionally omit all the built-ins.
        Self {
            version: Self::CURRENT_VERSION,
            enabled: true,
            looks: IndexMap::new(),
            enchanted_look: looks::DEFAULT.into(),
            only_real_enchantments: false,
            rules: Vec::new(),
            groups: IndexMap::new(),
            styles: Vec::new(),
            auto: AutoSettings::default(),
            contexts: Contexts::default(),
            performance: Performance::default(),
            lights: Lights::default(),
            trails: Trails::default(),
            trims: TrimGlow::default(),
            presets: Vec::new(),
            preview_item: PREVIEW_ITEM.into(),
            preview_enchanted: true,
        }
    }
}

impl JacarandaConfig {
    pub const CURRENT_VERSION: i32 = 4;

    pub fn defaults() -> Self {
        let mut config = Self {
            looks: looks::built_ins(),
            ..Self::default()
        };
        config.fix();
        config
    }

    pub(super) fn read_json(json: &str) -> serde_json::Result<Self> {
        let mut config: Self = serde_json::from_str(json)?;
        // Repairing a `Style` turns a null trail into a valid one. Inspect the
        // original field on old files to distinguish that from a saved trail.
        let null_trails = if config.version < 4 {
            serde_json::from_str::<LegacyTrails>(json)?
                .looks
                .unwrap_or_default()
                .into_iter()
                .filter_map(|(key, style)| style?.trail.is_none().then_some(key))
                .collect()
        } else {
            Vec::new()
        };
        config.repair(&null_trails);
        Ok(config)
    }

    pub fn fix(&mut self) {
        self.repair(&[]);
    }

    fn repair(&mut self, null_trails: &[String]) {
        let fresh = (self.version < Self::CURRENT_VERSION).then(looks::built_ins);
        if self.version < 2
            && let Some(fresh) = &fresh
        {
            for (id, width) in OLD_WIDTHS {
                if let (Some(saved), Some(current)) = (self.looks.get_mut(id), fresh.get(id))
                    && (saved.outline.width - width).abs() < 1e-4
                {
                    saved.outline.width = current.outline.width;
                }
            }
        }
        self.looks.values_mut().for_each(Style::fix);
        if self.version < 3
            && let Some(fresh) = &fresh
        {
            for (id, shipped) in looks::shipped_before_3() {
                if let (Some(saved), Some(current)) = (self.looks.get_mut(id), fresh.get(id))
                    && looks::same_as_shipped(saved, &shipped)
                {
                    let name = std::mem::take(&mut saved.name);
                    *saved = current.clone();
                    saved.name = name;
                }
            }
        }
        if let Some(fresh) = fresh {
            for id in null_trails {
                if let (Some(saved), Some(current)) = (self.looks.get_mut(id), fresh.get(id)) {
                    saved.trail = current.trail.clone();
                }
            }
        }
        if !self.looks.contains_key(looks::AUTO_BASE) {
            self.looks
                .insert(looks::AUTO_BASE.into(), looks::auto_base());
        }
        self.presets.retain(|layer| !layer.file.trim().is_empty());
        self.rules.iter_mut().for_each(Rule::fix);
        self.groups.values_mut().for_each(Group::fix);
        let mut seen = IndexSet::new();
        self.styles.retain(|id| {
            id != looks::AUTO_BASE && self.looks.contains_key(id) && seen.insert(id.clone())
        });
        self.auto.fix();
        self.performance.fix();
        self.lights.fix();
        self.trims.fix();
        if self.preview_item.trim().is_empty() {
            self.preview_item = PREVIEW_ITEM.into();
        }
        self.version = Self::CURRENT_VERSION;
    }

    pub fn copy(&self) -> Self {
        let mut copy = self.clone();
        copy.fix();
        copy
    }

    pub fn fresh_look_id(&self, name: &str) -> String {
        Self::fresh_id(name, |id| {
            matches!(id, looks::AUTO | looks::NONE) || self.looks.contains_key(id)
        })
    }

    pub fn fresh_group_id(&self, name: &str) -> String {
        Self::fresh_id(name, |id| self.groups.contains_key(id))
    }

    fn fresh_id(name: &str, taken: impl Fn(&str) -> bool) -> String {
        let base = slug(name);
        if !taken(&base) {
            return base;
        }
        for suffix in 2.. {
            let id = format!("{base}_{suffix}");
            if !taken(&id) {
                return id;
            }
        }
        unreachable!("unbounded identifier search")
    }
}

#[derive(Deserialize)]
struct LegacyTrails {
    looks: Option<IndexMap<String, Option<LegacyLook>>>,
}

#[derive(Deserialize)]
struct LegacyLook {
    #[serde(default = "trail_not_null")]
    trail: Option<IgnoredAny>,
}

fn trail_not_null() -> Option<IgnoredAny> {
    Some(IgnoredAny)
}

fn slug(name: &str) -> String {
    let mut id = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            id.push(c);
        } else if !id.is_empty() && !id.ends_with('_') {
            id.push('_');
        }
    }
    id.truncate(id.trim_end_matches('_').len());
    if id.is_empty() { "look".into() } else { id }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AutoSettings {
    pub smart_enchanted: bool,
    pub rare_items: bool,
    pub min_rarity: i32,
    pub families: bool,
    #[serde(deserialize_with = "null_default")]
    pub base: String,
    pub texture_palette: bool,
    #[serde(deserialize_with = "map_without_nulls")]
    pub family_overrides: IndexMap<String, FamilyOverride>,
}

impl Default for AutoSettings {
    fn default() -> Self {
        Self {
            smart_enchanted: false,
            rare_items: true,
            min_rarity: 1,
            families: false,
            base: looks::AUTO_BASE.into(),
            texture_palette: true,
            family_overrides: IndexMap::new(),
        }
    }
}

impl AutoSettings {
    pub fn fix(&mut self) {
        self.min_rarity = self.min_rarity.clamp(1, 3);
        if self.base.trim().is_empty() {
            self.base = looks::AUTO_BASE.into();
        }
        for settings in self.family_overrides.values_mut() {
            for gradient in [&mut settings.outline, &mut settings.glow]
                .into_iter()
                .flatten()
            {
                gradient.normalize();
            }
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct FamilyOverride {
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<Gradient>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<Gradient>,
}

impl Default for FamilyOverride {
    fn default() -> Self {
        Self {
            enabled: true,
            outline: None,
            glow: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Contexts {
    pub first_person: bool,
    pub particles_first_person: bool,
    pub third_person: bool,
    pub dropped: bool,
    pub item_frames: bool,
    pub other_entities: bool,
    pub armor: bool,
    pub gui: bool,
    pub gui_outline: bool,
    pub gui_glow: bool,
    pub gui_halo: bool,
    pub gui_glyphs: bool,
    pub gui_shading: bool,
    pub override_pack_outlines: bool,
}

impl Default for Contexts {
    fn default() -> Self {
        Self {
            first_person: true,
            particles_first_person: true,
            third_person: true,
            dropped: true,
            item_frames: true,
            other_entities: true,
            armor: true,
            gui: true,
            gui_outline: true,
            gui_glow: false,
            gui_halo: false,
            gui_glyphs: false,
            gui_shading: true,
            override_pack_outlines: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Lights {
    pub enabled: bool,
    pub built_in: bool,
    pub strength: f32,
    pub max_sources: i32,
    pub lamb_dynamic_lights: bool,
    pub iris_hand_light: bool,
    pub polytone: bool,
}

impl Default for Lights {
    fn default() -> Self {
        Self {
            enabled: true,
            built_in: true,
            strength: 1.0,
            max_sources: 8,
            lamb_dynamic_lights: true,
            iris_hand_light: true,
            polytone: true,
        }
    }
}

impl Lights {
    pub fn fix(&mut self) {
        self.strength = self.strength.clamp(0.0, 2.0);
        self.max_sources = self.max_sources.clamp(1, 32);
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Performance {
    pub max_particles: i32,
    pub max_vanilla_per_second: i32,
    pub effect_distance: f32,
    pub outline_distance: f32,
}

impl Default for Performance {
    fn default() -> Self {
        Self {
            max_particles: 800,
            max_vanilla_per_second: 120,
            effect_distance: 48.0,
            outline_distance: 96.0,
        }
    }
}

impl Performance {
    pub fn fix(&mut self) {
        self.max_particles = self.max_particles.clamp(0, 10_000);
        self.max_vanilla_per_second = self.max_vanilla_per_second.clamp(0, 2_000);
        self.effect_distance = self.effect_distance.clamp(4.0, 256.0);
        if !self.effect_distance.is_nan() && !self.outline_distance.is_nan() {
            self.outline_distance = self.outline_distance.min(512.0).max(self.effect_distance);
        } else {
            self.outline_distance = f32::NAN;
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Trails {
    pub enabled: bool,
    pub others: bool,
    pub first_person: bool,
    pub impacts: bool,
}

impl Default for Trails {
    fn default() -> Self {
        Self {
            enabled: true,
            others: true,
            first_person: true,
            impacts: true,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct TrimGlow {
    pub enabled: bool,
    pub pulse: bool,
    pub strength: f32,
    pub speed: f32,
    pub depth: f32,
}

impl Default for TrimGlow {
    fn default() -> Self {
        Self {
            enabled: false,
            pulse: false,
            strength: 1.0,
            speed: 0.5,
            depth: 0.8,
        }
    }
}

impl TrimGlow {
    fn now(&self, time: f32) -> f32 {
        let mut k = self.strength;
        if self.pulse {
            let wave = 0.5
                + 0.5 * (f64::from(time * self.speed) * std::f64::consts::PI * 2.0).sin() as f32;
            k *= 1.0 - self.depth * (1.0 - wave);
        }
        k
    }

    pub fn glow(&self, time: f32) -> f32 {
        if self.enabled {
            self.now(time) * 0.6
        } else {
            0.0
        }
    }

    pub fn fix(&mut self) {
        self.strength = self.strength.clamp(0.0, 1.0);
        self.speed = self.speed.clamp(0.05, 4.0);
        self.depth = self.depth.clamp(0.0, 1.0);
    }

    pub fn light(&self, packed: u32, time: f32) -> u32 {
        if !self.enabled {
            return packed;
        }
        let k = self.now(time);
        let brighten = |shift| {
            let level = ((packed >> shift) & 15_u32) as f32;
            (round(level + (15.0 - level) * k).min(15) as u32) << shift
        };
        (packed & !(15 << 4 | 15 << 20)) | brighten(4) | brighten(20)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_glow_raises_block_and_sky_light_without_touching_other_bits() {
        let mut trims = TrimGlow::default();
        assert_eq!(trims.light(0x5105_403b, 0.0), 0x5105_403b);
        trims.enabled = true;
        trims.strength = 0.5;
        assert_eq!(trims.light(0x5105_403b, 0.0), 0x5185_409b);
        trims.pulse = true;
        assert!((trims.glow(0.5) - 0.3).abs() < 1e-6);
        assert!((trims.glow(1.5) - 0.06).abs() < 1e-6);
    }

    #[test]
    fn identifiers_keep_custom_names_and_avoid_reserved_or_existing_ids() {
        let mut config = JacarandaConfig::defaults();
        config.groups.insert("steel_tools".into(), Group::default());
        assert_eq!(
            config.fresh_look_id(" / Classic  Glint ♥ "),
            "classic_glint_2"
        );
        assert_eq!(config.fresh_look_id("auto"), "auto_2");
        assert_eq!(config.fresh_group_id("Steel tools"), "steel_tools_2");
        assert_eq!(config.fresh_group_id("★"), "look");
    }
}
