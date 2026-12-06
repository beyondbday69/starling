//! Port of `punchy.client.bedrockitems.BedrockItemDefinition`: one
//! Bedrock item definition file (the `punchycake` definitions are
//! the shipped examples) — the items it claims, its geometry and
//! texture, its animation files and the per-action
//! `modelPartsAnimation` clips, display transforms, per-bone
//! emission and physics, and particle emitters. Parsed leniently,
//! field by field, as the Java parser is: a bad field drops that
//! field, not the definition; a definition with no items or no
//! geometry is not a definition.

use crate::client::animation::data::math::Vec3;
use crate::client::model::item_model_definition::ItemModelDefinition;
use serde_json::Value;
use std::collections::HashMap;

/// One `modelPartsAnimation` entry: an action type (`idle`,
/// `hand_in`, `hand_out`, `useItem`, `inspect`, …) and the clip it
/// plays on the item's own bones.
#[derive(Clone, Debug, PartialEq)]
pub struct ModelPartsAnimation {
    pub kind: String,
    pub animation: String,
}

/// One particle emitter entry: spawn `count` particles of `kind` at
/// `bone` when the named animation passes the time in
/// `on_animation` (`"<clip>@<seconds>"`, split here).
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleSpec {
    pub kind: String,
    pub bone: String,
    pub count: u32,
    pub life: f32,
    pub size: f32,
    pub spread: Vec3,
    pub velocity: Vec3,
    pub fullbright: bool,
    pub on_animation: Option<(String, f32)>,
}

/// One `bone_physics` entry: how a bone (a gift's lid, a bucket's
/// creature) reacts to falls and impacts, as percentages of the
/// base response.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BonePhysics {
    pub creature: bool,
    pub fall_translation_percent: f32,
    pub impact_translation_percent: f32,
    pub fall_inclination_percent: f32,
    pub impact_inclination_percent: f32,
    pub fall_slime_percent: f32,
}

impl Default for BonePhysics {
    fn default() -> Self {
        Self {
            creature: false,
            fall_translation_percent: 100.0,
            impact_translation_percent: 100.0,
            fall_inclination_percent: 100.0,
            impact_inclination_percent: 100.0,
            fall_slime_percent: 100.0,
        }
    }
}

/// A parsed Bedrock item definition.
#[derive(Clone, Debug, PartialEq)]
pub struct BedrockItemDefinition {
    /// Item ids this definition claims (`items`).
    pub items: Vec<String>,
    /// Only claim stacks carrying this custom name, when set.
    pub custom_name: Option<String>,
    /// Geometry resource (`geo`), e.g.
    /// `punchycake:punchy/model_parts_items/geo/punchy_gift.geo.json`.
    pub geo: String,
    /// Texture resource (`texture`), short form (`punchycake:item/…`).
    pub texture: String,
    /// Animation file resources (`animations`).
    pub animations: Vec<String>,
    /// Per-action clips over the item's own bones.
    pub model_parts_animations: Vec<ModelPartsAnimation>,
    /// Display transforms by context.
    pub display: ItemModelDefinition,
    /// Per-bone emission strength (`bone_emission`), 0–100+.
    pub bone_emission: HashMap<String, f32>,
    /// Per-bone physics (`bone_physics`).
    pub bone_physics: HashMap<String, BonePhysics>,
    /// Particle emitters (`particles`).
    pub particles: Vec<ParticleSpec>,
}

impl BedrockItemDefinition {
    /// Parse one definition file's text. `None` when the file has
    /// no usable `items`/`geo` pair (Java registers nothing then).
    pub fn parse(text: &str) -> Option<Self> {
        let root = serde_json::from_str::<Value>(text).ok()?;
        Self::parse_value(&root)
    }

    pub fn parse_value(root: &Value) -> Option<Self> {
        let items: Vec<String> = root
            .get("items")?
            .as_array()?
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .collect();
        let geo = root.get("geo")?.as_str()?.to_string();
        if items.is_empty() {
            return None;
        }
        let model_parts_animations = root
            .get("modelPartsAnimation")
            .and_then(Value::as_array)
            .map(|entries| {
                entries
                    .iter()
                    .filter_map(|entry| {
                        Some(ModelPartsAnimation {
                            kind: entry.get("type")?.as_str()?.to_string(),
                            animation: entry.get("animation")?.as_str()?.to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let bone_emission = root
            .get("bone_emission")
            .and_then(Value::as_object)
            .map(|map| {
                map.iter()
                    .filter_map(|(bone, value)| value.as_f64().map(|v| (bone.clone(), v as f32)))
                    .collect()
            })
            .unwrap_or_default();
        let bone_physics = root
            .get("bone_physics")
            .and_then(Value::as_object)
            .map(|map| {
                map.iter()
                    .map(|(bone, value)| (bone.clone(), parse_bone_physics(value)))
                    .collect()
            })
            .unwrap_or_default();
        let particles = root
            .get("particles")
            .and_then(Value::as_array)
            .map(|entries| entries.iter().filter_map(parse_particle).collect())
            .unwrap_or_default();
        Some(Self {
            items,
            custom_name: root
                .get("customName")
                .and_then(Value::as_str)
                .map(str::to_string),
            geo,
            texture: root
                .get("texture")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            animations: root
                .get("animations")
                .and_then(Value::as_array)
                .map(|files| {
                    files
                        .iter()
                        .filter_map(|file| file.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            model_parts_animations,
            display: ItemModelDefinition::parse(root),
            bone_emission,
            bone_physics,
            particles,
        })
    }

    /// The clip for an action type (`idle`, `hand_in`, …), if the
    /// definition assigns one.
    pub fn clip_for(&self, kind: &str) -> Option<&str> {
        self.model_parts_animations
            .iter()
            .find(|entry| entry.kind == kind)
            .map(|entry| entry.animation.as_str())
    }

    /// Emission strength of a bone (0 when unlisted).
    pub fn emission(&self, bone: &str) -> f32 {
        self.bone_emission.get(bone).copied().unwrap_or(0.0)
    }
}

fn parse_bone_physics(value: &Value) -> BonePhysics {
    let percent = |key: &str, default: f32| {
        value
            .get(key)
            .and_then(Value::as_f64)
            .map_or(default, |v| v as f32)
    };
    let mut physics = BonePhysics {
        creature: value
            .get("creature")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        fall_translation_percent: percent("fall_translation_percent", 100.0),
        impact_translation_percent: percent("impact_translation_percent", 100.0),
        fall_inclination_percent: percent("fall_inclination_percent", 100.0),
        impact_inclination_percent: percent("impact_inclination_percent", 100.0),
        fall_slime_percent: percent("fall_slime_percent", 100.0),
    };
    // The non-percent spellings, when present, are fractions.
    if let Some(v) = value.get("fall_inclination").and_then(Value::as_f64) {
        physics.fall_inclination_percent = v as f32 * 100.0;
    }
    physics
}

fn parse_particle(value: &Value) -> Option<ParticleSpec> {
    let on_animation = value
        .get("on_animation")
        .and_then(Value::as_str)
        .and_then(|text| {
            let (clip, at) = text.rsplit_once('@')?;
            Some((clip.to_string(), at.parse::<f32>().ok()?))
        });
    Some(ParticleSpec {
        kind: value.get("type")?.as_str()?.to_string(),
        bone: value
            .get("bone")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        count: value.get("count").and_then(Value::as_u64).unwrap_or(1) as u32,
        life: f32_of(value.get("life"), 1.0),
        size: f32_of(value.get("size"), 0.05),
        spread: vec3_of(value.get("spread")).unwrap_or(Vec3::ZERO),
        velocity: vec3_of(value.get("velocity")).unwrap_or(Vec3::ZERO),
        fullbright: value
            .get("fullbright")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        on_animation,
    })
}

fn vec3_of(value: Option<&Value>) -> Option<Vec3> {
    let array = value?.as_array()?;
    if array.len() < 3 {
        return None;
    }
    Some(Vec3::new(
        array[0].as_f64()? as f32,
        array[1].as_f64()? as f32,
        array[2].as_f64()? as f32,
    ))
}

fn f32_of(value: Option<&Value>, default: f32) -> f32 {
    value.and_then(Value::as_f64).map_or(default, |v| v as f32)
}
