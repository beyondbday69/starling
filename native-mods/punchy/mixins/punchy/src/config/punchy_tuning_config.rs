//! Port of `punchy.config.PunchyTuningConfig`'s **data model**: the
//! `Data` tree a `punchy_tuning.json` (or the bundled
//! `default_tuning.json` / `tuning_template.json`) parses into, and the
//! lookups the engine's resolver paths make of it (per-item custom
//! clips, per-item feature disables, custom groups, mix-pack
//! selections). Java's class also carries the mix-pack catalog,
//! profile delta saving and the workbench support code; those live in
//! `client::tuning` in the port, over this model.
//!
//! The model keeps Java's field shapes: entry types are structs with
//! all-optional fields (Gson), and the raw `JsonElement` slots Java
//! leaves uninterpreted at this layer (`when`, `sound`, `speed`, …)
//! stay `serde_json::Value` here.

use serde_json::Value;
use std::collections::BTreeMap;

/// Java's `FILE_NAME`.
pub const FILE_NAME: &str = "punchy_tuning.json";
/// Java's `MERGED_ANIMATION_SELECTION_FILE`.
pub const MERGED_SELECTION_FILE: &str = "merged_animation_selection.json";
/// Java's `MIX_DEFAULT_OPTION_ID`.
pub const MIX_DEFAULT_OPTION_ID: &str = "punchy_default";
/// Java's `BUILTIN_PACK_OPTION_ID`.
pub const BUILTIN_PACK_OPTION_ID: &str = "pack:punchy:punchy";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnimationRef {
    pub ref_type: Option<String>,
    pub name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detection {
    pub name: Option<String>,
    pub names: Vec<String>,
    pub radius: Option<i32>,
    pub offset_x: Option<i32>,
    pub offset_y: Option<i32>,
    pub offset_z: Option<i32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnimationVariation {
    pub name: Option<String>,
    pub state: Option<String>,
    pub states: Vec<String>,
    pub not_states: Vec<String>,
    pub direction: Option<String>,
    pub priority: Option<i32>,
    pub health_below: Option<f32>,
    pub health_above: Option<f32>,
    pub health_percent_below: Option<f32>,
    pub food_below: Option<i32>,
    pub food_above: Option<i32>,
    pub min_fall_distance: Option<f32>,
    pub in_water: Option<bool>,
    pub inside_water: Option<bool>,
    pub block_detection: Option<Detection>,
    pub weather_detection: Option<Detection>,
    pub time_detection: Option<Detection>,
    pub biome_detection: Option<Detection>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CustomFlags {
    pub sync_procedural_arm_animations: Option<bool>,
    pub walk_and_sprint_force: Option<i32>,
    pub remaining_procedural_animations_force: Option<i32>,
    pub movement_influence: Option<i32>,
    pub look_down_enter: Option<f32>,
    pub look_down_exit: Option<f32>,
    pub look_down_forward_offset: Option<f32>,
}

/// Java's `CustomAnimationEntry`: one per-item (or per-group) custom
/// animation definition. Only the fields the resolution paths read are
/// named; the rest of Java's fields ride in `extra` so a file
/// round-trips without loss.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CustomAnimationEntry {
    pub entry_type: Option<String>,
    pub key: Option<String>,
    pub id: Option<String>,
    pub title: Option<String>,
    pub items: Vec<String>,
    pub name: Option<String>,
    pub animation: Option<String>,
    pub attack_1: Option<String>,
    pub attack_2: Option<String>,
    pub attack_3: Option<String>,
    pub attack_4: Option<String>,
    pub attack_5: Option<String>,
    pub attack_6: Option<String>,
    pub critical_hit: Option<String>,
    pub start: Option<String>,
    pub looping: Option<String>,
    pub end: Option<String>,
    pub close_animation: Option<String>,
    pub throw_animation: Option<String>,
    pub pull_animation: Option<String>,
    pub stage_1: Option<String>,
    pub stage_2: Option<String>,
    pub stage_3: Option<String>,
    pub keep_looping: Option<String>,
    pub trigger_on_input: Option<bool>,
    pub disable_walk_on_water: Option<bool>,
    pub disable_dry_out: Option<bool>,
    pub disable_swim_animation: Option<bool>,
    pub disable_mining_animation: Option<bool>,
    pub skip_blend_in: Option<bool>,
    pub skip_blend_out: Option<bool>,
    pub skip_hand_equip: Option<bool>,
    pub stop_immediate: Option<bool>,
    pub in_water: Option<bool>,
    pub inside_water: Option<bool>,
    pub variations: Vec<AnimationVariation>,
    pub custom_flags: Option<CustomFlags>,
    pub extra: BTreeMap<String, Value>,
}

impl CustomAnimationEntry {
    /// The clip this entry assigns to a type key (`attack`, `inspect`,
    /// …), Java's per-type field naming: the type's own field when the
    /// entry is typed, else the generic `animation`/`name`.
    pub fn clip_for(&self, type_key: &str) -> Option<&str> {
        let norm = type_key.replace(['-', ' '], "_").to_ascii_lowercase();
        let field = match norm.as_str() {
            "attack_1" => self.attack_1.as_deref(),
            "attack_2" => self.attack_2.as_deref(),
            "attack_3" => self.attack_3.as_deref(),
            "attack_4" => self.attack_4.as_deref(),
            "attack_5" => self.attack_5.as_deref(),
            "attack_6" => self.attack_6.as_deref(),
            "critical_hit" | "critical" => self.critical_hit.as_deref(),
            "start" => self.start.as_deref(),
            "looping" | "loop" => self.looping.as_deref(),
            "end" => self.end.as_deref(),
            "close" | "close_animation" => self.close_animation.as_deref(),
            _ => None,
        };
        field
            .or(self.animation.as_deref())
            .or(self.name.as_deref())
            .filter(|s| !s.is_empty())
    }

    /// Whether this entry applies to an item id (Java's
    /// `matchesItemList`: exact id, `namespace:*` and group names are
    /// resolved by the caller through `TuningData::entries_for_item`).
    pub fn matches_item(&self, item_id: &str) -> bool {
        self.items.iter().any(|candidate| {
            candidate == item_id
                || (candidate.ends_with(":*")
                    && item_id.starts_with(candidate.strip_suffix('*').unwrap_or(candidate)))
        })
    }
}

/// Java's `GroupEntry` (the `item` map's values): the per-type custom
/// clips for one item/group key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupEntry {
    pub types: BTreeMap<String, String>,
    pub extra: BTreeMap<String, Value>,
}

/// Java's `SpecificEntry` / `EnchantmentVariant` (the `itemSpecific`
/// map's values).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpecificEntry {
    pub types: BTreeMap<String, String>,
    pub extra: BTreeMap<String, Value>,
}

/// Java's `Pose` (the proxy maps' values): a free-form pose object;
/// the proxy tunings of Stage 3 read it as JSON, so it stays a value.
pub type Pose = BTreeMap<String, Value>;

/// Java's `SideSet`: per-side transform sets (empty-hand / global
/// arm/item tuning), kept as values for the same reason as `Pose`.
pub type SideSet = BTreeMap<String, Value>;

/// Java's `EmptyHandEntry`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmptyHandEntry {
    pub transforms: Option<SideSet>,
    pub arm_transforms: Option<SideSet>,
    pub physics: Option<Value>,
    pub disable_sprint_lateral_tilt: Option<bool>,
    pub disable_mining_animation: Option<bool>,
    pub keep_arm_tuning: Option<bool>,
    pub keep_trigger_arm_tuning: Option<bool>,
    pub keep_arm_tuning_l: Option<bool>,
    pub keep_arm_tuning_r: Option<bool>,
    pub extra: BTreeMap<String, Value>,
}

/// Java's `CustomGroupDefinition`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CustomGroupDefinition {
    pub name: Option<String>,
    pub items: Vec<String>,
}

/// `PunchyTuningConfig.Data`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TuningData {
    pub item: BTreeMap<String, GroupEntry>,
    pub default_animations: Option<Vec<CustomAnimationEntry>>,
    pub arm_mesh: BTreeMap<String, SideSet>,
    pub global_item: Option<SideSet>,
    pub global_arm: Option<SideSet>,
    pub empty_hand: Option<EmptyHandEntry>,
    pub spatial_gui_compat: Option<EmptyHandEntry>,
    pub chest_proxy: BTreeMap<String, Pose>,
    pub fluid_proxy: BTreeMap<String, Pose>,
    pub enchant_particle_proxy: BTreeMap<String, Pose>,
    pub paddle_proxy: BTreeMap<String, Pose>,
    pub fishing_line_proxy: BTreeMap<String, Pose>,
    pub item_specific: BTreeMap<String, SpecificEntry>,
    pub custom_groups: Option<Vec<CustomGroupDefinition>>,
}

fn str_field(obj: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    obj.get(key).and_then(Value::as_str).map(str::to_string)
}
fn bool_field(obj: &serde_json::Map<String, Value>, key: &str) -> Option<bool> {
    obj.get(key).and_then(Value::as_bool)
}
fn f32_field(obj: &serde_json::Map<String, Value>, key: &str) -> Option<f32> {
    obj.get(key).and_then(Value::as_f64).map(|v| v as f32)
}
fn i32_field(obj: &serde_json::Map<String, Value>, key: &str) -> Option<i32> {
    obj.get(key).and_then(Value::as_i64).map(|v| v as i32)
}
fn str_list(obj: &serde_json::Map<String, Value>, key: &str) -> Vec<String> {
    obj.get(key)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

const ENTRY_KNOWN_KEYS: &[&str] = &[
    "type",
    "key",
    "id",
    "title",
    "items",
    "name",
    "animation",
    "attack_1",
    "attack_2",
    "attack_3",
    "attack_4",
    "attack_5",
    "attack_6",
    "critical_hit",
    "start",
    "looping",
    "end",
    "close_animation",
    "throw_animation",
    "pull_animation",
    "stage_1",
    "stage_2",
    "stage_3",
    "keep_looping",
    "trigger_on_input",
    "disable_walk_on_water",
    "disable_dry_out",
    "disable_swim_animation",
    "disable_mining_animation",
    "skip_blend_in",
    "skip_blend_out",
    "skip_hand_equip",
    "stop_immediate",
    "in_water",
    "inside_water",
    "variations",
    "customFlags",
];

fn parse_variation(v: &Value) -> AnimationVariation {
    let Some(obj) = v.as_object() else {
        return AnimationVariation::default();
    };
    let detection = |key: &str| -> Option<Detection> {
        let o = obj.get(key)?.as_object()?;
        Some(Detection {
            name: str_field(o, "block")
                .or_else(|| str_field(o, "biome"))
                .or_else(|| str_field(o, "weather"))
                .or_else(|| str_field(o, "time")),
            names: str_list(o, "blocks")
                .into_iter()
                .chain(str_list(o, "biomes"))
                .collect(),
            radius: i32_field(o, "radius"),
            offset_x: i32_field(o, "offsetX"),
            offset_y: i32_field(o, "offsetY"),
            offset_z: i32_field(o, "offsetZ"),
        })
    };
    AnimationVariation {
        name: str_field(obj, "name"),
        state: str_field(obj, "state"),
        states: str_list(obj, "states"),
        not_states: str_list(obj, "not_states"),
        direction: str_field(obj, "direction"),
        priority: i32_field(obj, "priority"),
        health_below: f32_field(obj, "health_below"),
        health_above: f32_field(obj, "health_above"),
        health_percent_below: f32_field(obj, "health_percent_below"),
        food_below: i32_field(obj, "food_below"),
        food_above: i32_field(obj, "food_above"),
        min_fall_distance: f32_field(obj, "min_fall_distance"),
        in_water: bool_field(obj, "in_water"),
        inside_water: bool_field(obj, "inside_water"),
        block_detection: detection("block_detection"),
        weather_detection: detection("weather_detection"),
        time_detection: detection("time_detection"),
        biome_detection: detection("biome_detection"),
    }
}

fn parse_entry(v: &Value) -> CustomAnimationEntry {
    let Some(obj) = v.as_object() else {
        return CustomAnimationEntry::default();
    };
    let mut extra = BTreeMap::new();
    for (k, val) in obj {
        if !ENTRY_KNOWN_KEYS.contains(&k.as_str()) {
            extra.insert(k.clone(), val.clone());
        }
    }
    CustomAnimationEntry {
        entry_type: str_field(obj, "type"),
        key: str_field(obj, "key"),
        id: str_field(obj, "id"),
        title: str_field(obj, "title"),
        items: str_list(obj, "items"),
        name: str_field(obj, "name"),
        animation: str_field(obj, "animation"),
        attack_1: str_field(obj, "attack_1"),
        attack_2: str_field(obj, "attack_2"),
        attack_3: str_field(obj, "attack_3"),
        attack_4: str_field(obj, "attack_4"),
        attack_5: str_field(obj, "attack_5"),
        attack_6: str_field(obj, "attack_6"),
        critical_hit: str_field(obj, "critical_hit"),
        start: str_field(obj, "start"),
        looping: str_field(obj, "looping"),
        end: str_field(obj, "end"),
        close_animation: str_field(obj, "close_animation"),
        throw_animation: str_field(obj, "throw_animation"),
        pull_animation: str_field(obj, "pull_animation"),
        stage_1: str_field(obj, "stage_1"),
        stage_2: str_field(obj, "stage_2"),
        stage_3: str_field(obj, "stage_3"),
        keep_looping: str_field(obj, "keep_looping"),
        trigger_on_input: bool_field(obj, "trigger_on_input"),
        disable_walk_on_water: bool_field(obj, "disable_walk_on_water"),
        disable_dry_out: bool_field(obj, "disable_dry_out"),
        disable_swim_animation: bool_field(obj, "disable_swim_animation"),
        disable_mining_animation: bool_field(obj, "disable_mining_animation"),
        skip_blend_in: bool_field(obj, "skip_blend_in"),
        skip_blend_out: bool_field(obj, "skip_blend_out"),
        skip_hand_equip: bool_field(obj, "skip_hand_equip"),
        stop_immediate: bool_field(obj, "stop_immediate"),
        in_water: bool_field(obj, "in_water"),
        inside_water: bool_field(obj, "inside_water"),
        variations: obj
            .get("variations")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(parse_variation).collect())
            .unwrap_or_default(),
        custom_flags: obj
            .get("customFlags")
            .and_then(Value::as_object)
            .map(|o| CustomFlags {
                sync_procedural_arm_animations: bool_field(o, "syncProceduralArmAnimations"),
                walk_and_sprint_force: i32_field(o, "walkAndSprintForce"),
                remaining_procedural_animations_force: i32_field(
                    o,
                    "remainingProceduralAnimationsForce",
                ),
                movement_influence: i32_field(o, "movementInfluence"),
                look_down_enter: f32_field(o, "lookDownEnter"),
                look_down_exit: f32_field(o, "lookDownExit"),
                look_down_forward_offset: f32_field(o, "lookDownForwardOffset"),
            }),
        extra,
    }
}

fn parse_typed_map<T>(
    obj: &serde_json::Map<String, Value>,
    key: &str,
    mut make: impl FnMut(&serde_json::Map<String, Value>) -> T,
) -> BTreeMap<String, T> {
    obj.get(key)
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_object().map(|vo| (k.clone(), make(vo))))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_pose_map(
    obj: &serde_json::Map<String, Value>,
    key: &str,
) -> BTreeMap<String, BTreeMap<String, Value>> {
    parse_typed_map(obj, key, |o| {
        o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
    })
}

fn parse_empty_hand(v: &Value) -> Option<EmptyHandEntry> {
    let obj = v.as_object()?;
    let side_set = |key: &str| -> Option<SideSet> {
        obj.get(key)
            .and_then(Value::as_object)
            .map(|o| o.clone().into_iter().collect())
    };
    Some(EmptyHandEntry {
        transforms: side_set("transforms"),
        arm_transforms: side_set("armTransforms"),
        physics: obj.get("physics").cloned(),
        disable_sprint_lateral_tilt: bool_field(obj, "disableSprintLateralTilt"),
        disable_mining_animation: bool_field(obj, "disableMiningAnimation"),
        keep_arm_tuning: bool_field(obj, "keepArmTuning"),
        keep_trigger_arm_tuning: bool_field(obj, "keepTriggerArmTuning"),
        keep_arm_tuning_l: bool_field(obj, "keepArmTuningL"),
        keep_arm_tuning_r: bool_field(obj, "keepArmTuningR"),
        extra: BTreeMap::new(),
    })
}

impl TuningData {
    /// Parse a tuning file's text (Java's Gson load of `Data`).
    pub fn from_json(text: &str) -> Self {
        let Ok(value) = serde_json::from_str::<Value>(text) else {
            return Self::default();
        };
        let Some(obj) = value.as_object() else {
            return Self::default();
        };
        let group = |o: &serde_json::Map<String, Value>| {
            let mut types = BTreeMap::new();
            let mut extra = BTreeMap::new();
            for (k, v) in o {
                match v.as_str() {
                    Some(s) => {
                        types.insert(k.clone(), s.to_string());
                    }
                    None => {
                        extra.insert(k.clone(), v.clone());
                    }
                }
            }
            GroupEntry { types, extra }
        };
        let specific = |o: &serde_json::Map<String, Value>| {
            let (types, extra) = {
                let mut types = BTreeMap::new();
                let mut extra = BTreeMap::new();
                for (k, v) in o {
                    match v.as_str() {
                        Some(s) => {
                            types.insert(k.clone(), s.to_string());
                        }
                        None => {
                            extra.insert(k.clone(), v.clone());
                        }
                    }
                }
                (types, extra)
            };
            SpecificEntry { types, extra }
        };
        Self {
            item: parse_typed_map(obj, "item", group),
            default_animations: obj
                .get("default_animations")
                .and_then(Value::as_array)
                .map(|a| a.iter().map(parse_entry).collect()),
            arm_mesh: parse_pose_map(obj, "armMesh"),
            global_item: obj
                .get("globalItem")
                .and_then(Value::as_object)
                .map(|o| o.clone().into_iter().collect()),
            global_arm: obj
                .get("globalArm")
                .and_then(Value::as_object)
                .map(|o| o.clone().into_iter().collect()),
            empty_hand: obj.get("emptyHand").and_then(parse_empty_hand),
            spatial_gui_compat: obj.get("spatialGuiCompat").and_then(parse_empty_hand),
            chest_proxy: parse_pose_map(obj, "chestProxy"),
            fluid_proxy: parse_pose_map(obj, "fluidProxy"),
            enchant_particle_proxy: parse_pose_map(obj, "enchantParticleProxy"),
            paddle_proxy: parse_pose_map(obj, "paddleProxy"),
            fishing_line_proxy: parse_pose_map(obj, "fishingLineProxy"),
            item_specific: parse_typed_map(obj, "itemSpecific", specific),
            custom_groups: obj.get("customGroups").and_then(Value::as_array).map(|a| {
                a.iter()
                    .filter_map(|v| {
                        v.as_object().map(|o| CustomGroupDefinition {
                            name: str_field(o, "name"),
                            items: str_list(o, "items"),
                        })
                    })
                    .collect()
            }),
        }
    }

    /// Serialize back to the tuning file's JSON shape (the inverse
    /// of `from_json`; Java's Gson save). Fields at their defaults
    /// are omitted, as Gson omits nulls; `extra` slots ride back
    /// verbatim, so a load → save → load round-trip is stable.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self.to_value()).unwrap_or_else(|_| "{}".to_string())
    }

    /// The tuning data as a JSON value (see `to_json`).
    pub fn to_value(&self) -> Value {
        let mut m = serde_json::Map::new();
        let typed = |map: &BTreeMap<String, GroupEntry>| -> Value {
            Value::Object(
                map.iter()
                    .map(|(k, e)| (k.clone(), group_entry_value(e)))
                    .collect(),
            )
        };
        if !self.item.is_empty() {
            m.insert("item".to_string(), typed(&self.item));
        }
        if let Some(entries) = &self.default_animations {
            m.insert(
                "default_animations".to_string(),
                Value::Array(entries.iter().map(entry_value).collect()),
            );
        }
        let poses = |map: &BTreeMap<String, Pose>| -> Value {
            Value::Object(
                map.iter()
                    .map(|(k, p)| {
                        (
                            k.clone(),
                            Value::Object(p.iter().map(|(a, b)| (a.clone(), b.clone())).collect()),
                        )
                    })
                    .collect(),
            )
        };
        if !self.arm_mesh.is_empty() {
            m.insert("armMesh".to_string(), poses(&self.arm_mesh));
        }
        let side_set = |s: &SideSet| -> Value {
            Value::Object(s.iter().map(|(a, b)| (a.clone(), b.clone())).collect())
        };
        if let Some(s) = &self.global_item {
            m.insert("globalItem".to_string(), side_set(s));
        }
        if let Some(s) = &self.global_arm {
            m.insert("globalArm".to_string(), side_set(s));
        }
        if let Some(e) = &self.empty_hand {
            m.insert("emptyHand".to_string(), empty_hand_value(e));
        }
        if let Some(e) = &self.spatial_gui_compat {
            m.insert("spatialGuiCompat".to_string(), empty_hand_value(e));
        }
        for (key, map) in [
            ("chestProxy", &self.chest_proxy),
            ("fluidProxy", &self.fluid_proxy),
            ("enchantParticleProxy", &self.enchant_particle_proxy),
            ("paddleProxy", &self.paddle_proxy),
            ("fishingLineProxy", &self.fishing_line_proxy),
        ] {
            if !map.is_empty() {
                m.insert(key.to_string(), poses(map));
            }
        }
        if !self.item_specific.is_empty() {
            m.insert(
                "itemSpecific".to_string(),
                Value::Object(
                    self.item_specific
                        .iter()
                        .map(|(k, e)| {
                            (
                                k.clone(),
                                group_entry_value(&GroupEntry {
                                    types: e.types.clone(),
                                    extra: e.extra.clone(),
                                }),
                            )
                        })
                        .collect(),
                ),
            );
        }
        if let Some(groups) = &self.custom_groups {
            m.insert(
                "customGroups".to_string(),
                Value::Array(
                    groups
                        .iter()
                        .map(|g| {
                            let mut o = serde_json::Map::new();
                            if let Some(name) = &g.name {
                                o.insert("name".to_string(), json!(name));
                            }
                            if !g.items.is_empty() {
                                o.insert("items".to_string(), json!(g.items));
                            }
                            Value::Object(o)
                        })
                        .collect(),
                ),
            );
        }
        Value::Object(m)
    }

    /// The custom groups' item lists by group name (Java's
    /// `REGISTRY_CUSTOM_GROUPS` + the file's own definitions).
    pub fn group_items(&self, group: &str) -> Option<&[String]> {
        self.custom_groups
            .as_ref()?
            .iter()
            .find(|g| g.name.as_deref() == Some(group))
            .map(|g| g.items.as_slice())
    }

    /// Every custom entry applying to an item: the `item` map's groups
    /// whose key names the item or one of its groups, plus the
    /// `default_animations` entries whose item list matches. This is
    /// the tuning step of the custom-clip resolution chain.
    pub fn entries_for_item(&self, item_id: &str) -> Vec<CustomAnimationEntry> {
        let mut out = Vec::new();
        if let Some(defaults) = &self.default_animations {
            out.extend(defaults.iter().filter(|e| e.matches_item(item_id)).cloned());
        }
        out
    }

    /// The custom clip a tuning entry assigns to `type_key` for an
    /// item: the `item` map first (keyed by item id, then by each
    /// custom group containing the item), then `default_animations`.
    pub fn custom_clip(&self, item_id: &str, type_key: &str) -> Option<String> {
        let norm = type_key.replace(['-', ' '], "_").to_ascii_lowercase();
        let mut keys: Vec<&str> = vec![item_id];
        if let Some(groups) = &self.custom_groups {
            for g in groups {
                if let Some(name) = &g.name {
                    if g.items.iter().any(|i| i == item_id) {
                        keys.push(name);
                    }
                }
            }
        }
        for key in &keys {
            if let Some(entry) = self.item.get(*key) {
                if let Some(clip) = entry.types.get(&norm) {
                    return Some(clip.clone());
                }
            }
            if let Some(entry) = self.item_specific.get(*key) {
                if let Some(clip) = entry.types.get(&norm) {
                    return Some(clip.clone());
                }
            }
        }
        for entry in self.entries_for_item(item_id) {
            if let Some(clip) = entry.clip_for(type_key) {
                return Some(clip.to_string());
            }
        }
        None
    }

    /// Java's per-item feature disables (`isMiningAnimationDisabledForStack`
    /// and family): any matching entry or specific entry flagging it.
    pub fn is_disabled_for(&self, item_id: &str, flag: &str) -> bool {
        let entry_flag = |e: &CustomAnimationEntry| match flag {
            "disable_mining_animation" => e.disable_mining_animation,
            "disable_walk_on_water" => e.disable_walk_on_water,
            "disable_dry_out" => e.disable_dry_out,
            "disable_swim_animation" => e.disable_swim_animation,
            _ => None,
        };
        self.entries_for_item(item_id)
            .iter()
            .any(|e| entry_flag(e) == Some(true))
    }

    /// The triggerable definitions the tuning surface declares: the
    /// `default_animations` entries with `trigger_on_input` set, keyed
    /// by their `key`/`id` (Java's triggerable entries are
    /// custom-animation entries bound to a key).
    pub fn triggerable_entries(&self) -> Vec<CustomAnimationEntry> {
        self.default_animations
            .as_ref()
            .map(|entries| {
                entries
                    .iter()
                    .filter(|e| e.trigger_on_input == Some(true))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
}

use serde_json::json;

/// A `GroupEntry`/`SpecificEntry` back to its object shape: the
/// string type map plus the non-string extras.
fn group_entry_value(e: &GroupEntry) -> Value {
    let mut o = serde_json::Map::new();
    for (k, v) in &e.types {
        o.insert(k.clone(), json!(v));
    }
    for (k, v) in &e.extra {
        o.insert(k.clone(), v.clone());
    }
    Value::Object(o)
}

/// An `EmptyHandEntry` back to its object shape (named fields only;
/// the parser drops unknown keys for this entry type).
fn empty_hand_value(e: &EmptyHandEntry) -> Value {
    let mut o = serde_json::Map::new();
    let side_set = |s: &SideSet| -> Value {
        Value::Object(s.iter().map(|(a, b)| (a.clone(), b.clone())).collect())
    };
    if let Some(s) = &e.transforms {
        o.insert("transforms".to_string(), side_set(s));
    }
    if let Some(s) = &e.arm_transforms {
        o.insert("armTransforms".to_string(), side_set(s));
    }
    if let Some(p) = &e.physics {
        o.insert("physics".to_string(), p.clone());
    }
    let b = |o: &mut serde_json::Map<String, Value>, k: &str, v: Option<bool>| {
        if let Some(v) = v {
            o.insert(k.to_string(), json!(v));
        }
    };
    b(
        &mut o,
        "disableSprintLateralTilt",
        e.disable_sprint_lateral_tilt,
    );
    b(&mut o, "disableMiningAnimation", e.disable_mining_animation);
    b(&mut o, "keepArmTuning", e.keep_arm_tuning);
    b(&mut o, "keepTriggerArmTuning", e.keep_trigger_arm_tuning);
    b(&mut o, "keepArmTuningL", e.keep_arm_tuning_l);
    b(&mut o, "keepArmTuningR", e.keep_arm_tuning_r);
    Value::Object(o)
}

/// A `CustomAnimationEntry` back to its object shape.
fn entry_value(e: &CustomAnimationEntry) -> Value {
    let mut o = serde_json::Map::new();
    for (k, v) in &e.extra {
        o.insert(k.clone(), v.clone());
    }
    let s = |o: &mut serde_json::Map<String, Value>, k: &str, v: &Option<String>| {
        if let Some(v) = v {
            o.insert(k.to_string(), json!(v));
        }
    };
    let b = |o: &mut serde_json::Map<String, Value>, k: &str, v: Option<bool>| {
        if let Some(v) = v {
            o.insert(k.to_string(), json!(v));
        }
    };
    s(&mut o, "type", &e.entry_type);
    s(&mut o, "key", &e.key);
    s(&mut o, "id", &e.id);
    s(&mut o, "title", &e.title);
    if !e.items.is_empty() {
        o.insert("items".to_string(), json!(e.items));
    }
    s(&mut o, "name", &e.name);
    s(&mut o, "animation", &e.animation);
    s(&mut o, "attack_1", &e.attack_1);
    s(&mut o, "attack_2", &e.attack_2);
    s(&mut o, "attack_3", &e.attack_3);
    s(&mut o, "attack_4", &e.attack_4);
    s(&mut o, "attack_5", &e.attack_5);
    s(&mut o, "attack_6", &e.attack_6);
    s(&mut o, "critical_hit", &e.critical_hit);
    s(&mut o, "start", &e.start);
    s(&mut o, "looping", &e.looping);
    s(&mut o, "end", &e.end);
    s(&mut o, "close_animation", &e.close_animation);
    s(&mut o, "throw_animation", &e.throw_animation);
    s(&mut o, "pull_animation", &e.pull_animation);
    s(&mut o, "stage_1", &e.stage_1);
    s(&mut o, "stage_2", &e.stage_2);
    s(&mut o, "stage_3", &e.stage_3);
    s(&mut o, "keep_looping", &e.keep_looping);
    b(&mut o, "trigger_on_input", e.trigger_on_input);
    b(&mut o, "disable_walk_on_water", e.disable_walk_on_water);
    b(&mut o, "disable_dry_out", e.disable_dry_out);
    b(&mut o, "disable_swim_animation", e.disable_swim_animation);
    b(
        &mut o,
        "disable_mining_animation",
        e.disable_mining_animation,
    );
    b(&mut o, "skip_blend_in", e.skip_blend_in);
    b(&mut o, "skip_blend_out", e.skip_blend_out);
    b(&mut o, "skip_hand_equip", e.skip_hand_equip);
    b(&mut o, "stop_immediate", e.stop_immediate);
    b(&mut o, "in_water", e.in_water);
    b(&mut o, "inside_water", e.inside_water);
    if !e.variations.is_empty() {
        o.insert(
            "variations".to_string(),
            Value::Array(e.variations.iter().map(variation_value).collect()),
        );
    }
    if let Some(f) = &e.custom_flags {
        let mut fo = serde_json::Map::new();
        b(
            &mut fo,
            "syncProceduralArmAnimations",
            f.sync_procedural_arm_animations,
        );
        let i = |o: &mut serde_json::Map<String, Value>, k: &str, v: Option<i32>| {
            if let Some(v) = v {
                o.insert(k.to_string(), json!(v));
            }
        };
        let fl = |o: &mut serde_json::Map<String, Value>, k: &str, v: Option<f32>| {
            if let Some(v) = v {
                o.insert(k.to_string(), json!(v));
            }
        };
        i(&mut fo, "walkAndSprintForce", f.walk_and_sprint_force);
        i(
            &mut fo,
            "remainingProceduralAnimationsForce",
            f.remaining_procedural_animations_force,
        );
        i(&mut fo, "movementInfluence", f.movement_influence);
        fl(&mut fo, "lookDownEnter", f.look_down_enter);
        fl(&mut fo, "lookDownExit", f.look_down_exit);
        fl(&mut fo, "lookDownForwardOffset", f.look_down_forward_offset);
        o.insert("customFlags".to_string(), Value::Object(fo));
    }
    Value::Object(o)
}

/// An `AnimationVariation` back to its object shape. Detections
/// serialize under the `block`/`blocks` keys (the parser reads the
/// name from any of block/biome/weather/time and the names from
/// blocks/biomes, so this shape re-parses to the same value).
fn variation_value(v: &AnimationVariation) -> Value {
    let mut o = serde_json::Map::new();
    let s = |o: &mut serde_json::Map<String, Value>, k: &str, val: &Option<String>| {
        if let Some(val) = val {
            o.insert(k.to_string(), json!(val));
        }
    };
    let i = |o: &mut serde_json::Map<String, Value>, k: &str, val: Option<i32>| {
        if let Some(val) = val {
            o.insert(k.to_string(), json!(val));
        }
    };
    let f = |o: &mut serde_json::Map<String, Value>, k: &str, val: Option<f32>| {
        if let Some(val) = val {
            o.insert(k.to_string(), json!(val));
        }
    };
    let b = |o: &mut serde_json::Map<String, Value>, k: &str, val: Option<bool>| {
        if let Some(val) = val {
            o.insert(k.to_string(), json!(val));
        }
    };
    s(&mut o, "name", &v.name);
    s(&mut o, "state", &v.state);
    if !v.states.is_empty() {
        o.insert("states".to_string(), json!(v.states));
    }
    if !v.not_states.is_empty() {
        o.insert("not_states".to_string(), json!(v.not_states));
    }
    s(&mut o, "direction", &v.direction);
    i(&mut o, "priority", v.priority);
    f(&mut o, "health_below", v.health_below);
    f(&mut o, "health_above", v.health_above);
    f(&mut o, "health_percent_below", v.health_percent_below);
    i(&mut o, "food_below", v.food_below);
    i(&mut o, "food_above", v.food_above);
    f(&mut o, "min_fall_distance", v.min_fall_distance);
    b(&mut o, "in_water", v.in_water);
    b(&mut o, "inside_water", v.inside_water);
    let det = |d: &Detection| -> Value {
        let mut o = serde_json::Map::new();
        s(&mut o, "block", &d.name);
        if !d.names.is_empty() {
            o.insert("blocks".to_string(), json!(d.names));
        }
        i(&mut o, "radius", d.radius);
        i(&mut o, "offsetX", d.offset_x);
        i(&mut o, "offsetY", d.offset_y);
        i(&mut o, "offsetZ", d.offset_z);
        Value::Object(o)
    };
    if let Some(d) = &v.block_detection {
        o.insert("block_detection".to_string(), det(d));
    }
    if let Some(d) = &v.weather_detection {
        o.insert("weather_detection".to_string(), det(d));
    }
    if let Some(d) = &v.time_detection {
        o.insert("time_detection".to_string(), det(d));
    }
    if let Some(d) = &v.biome_detection {
        o.insert("biome_detection".to_string(), det(d));
    }
    Value::Object(o)
}
