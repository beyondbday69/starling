//! Port of `punchy.config.PunchyConfig` (the `Data` model only; Java's
//! static holder becomes the engine-owned value the glue loads through
//! the host's per-mod setting store, under the same file name
//! `punchy_config.json` and the same JSON shape: Gson field names).
//!
//! Parity notes (from the Java source, not from memory):
//! - The three compat flags are declared `= false` in Java but the
//!   `Data()` constructor's `p32$compatOn()` sets them `true` before
//!   anything reads them, and Gson runs that constructor — so the
//!   effective defaults are `true`, which is what `Default` uses here.
//! - The freeze flags' persisted key is the `@SerializedName` value
//!   (`enableFreezeShake` / `enableFreezeArmOverlay`); the alternate
//!   names (`disableFreezeShake` …) are accepted on load.
//! - The nullable options keep Java's tri-state: `None` = unset.
//!   Accessors reproduce Java's effective values (`inspect_volume`
//!   defaults to 1.0 and clamps to [0, 1]; `built_in_mod_support`
//!   defaults to true; the others default to false).
//! - Load-time sanitising mirrors Java's `normalize`: the four floats
//!   clamp to their ranges and the nullable options collapse to the
//!   single meaningful value (`inspectVolume` ≥ 0.999 or non-finite
//!   becomes unset, `showEmptyOffhand` keeps only `true`,
//!   `builtInModSupport` keeps only `false`, `birthdayAnimations`
//!   keeps only `true`).

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const FILE_NAME: &str = "punchy_config.json";

pub const ANIMATION_SPEED_DEFAULT: f32 = 5.5;
pub const ANIMATION_SPEED_MIN: f32 = 0.5;
pub const ANIMATION_SPEED_MAX: f32 = 7.0;
pub const FIRSTPERSON_HIDE_PITCH_DEFAULT: f32 = 60.0;
pub const FIRSTPERSON_HIDE_PITCH_MIN: f32 = 0.0;
pub const FIRSTPERSON_HIDE_PITCH_MAX: f32 = 90.0;
/// Above this pitch the FP model hide reads as "never hide".
pub const FIRSTPERSON_HIDE_PITCH_NEVER_THRESHOLD: f32 = 85.0;
pub const SPRINT_ARM_SWING_INTENSITY_DEFAULT: f32 = 1.0;
pub const SPRINT_ARM_SWING_SPEED_DEFAULT: f32 = 0.0;

/// `PunchyConfig.Data`: every field, in Java's declaration order.
#[derive(Clone, Debug, PartialEq)]
pub struct PunchyConfig {
    pub render_armor_arms_fp: bool,
    pub interactive_stuff_compat: bool,
    pub spatial_gui_compat: bool,
    pub bettercombat_compat: bool,
    pub sword_blocking_compat: bool,
    pub animation_speed: f32,
    pub enable_mod: bool,
    pub enable_tuning: bool,
    pub disable_resource_pack_model_parts: bool,
    pub disable_arm_physics: bool,
    pub disable_native_item_physics: bool,
    pub disable_boat_minecart_raft_models: bool,
    pub disable_piston_models: bool,
    pub disable_chest_models: bool,
    pub disable_enchanting_table_models: bool,
    pub disable_boat_first_person_animations: bool,
    pub disable_enhanced_fire_arm_effects: bool,
    pub enable_crawl_animation: bool,
    pub enable_climb_animation: bool,
    pub enable_swim_animation: bool,
    pub enable_elytra_flight_animation: bool,
    pub enable_camera_animations: bool,
    pub disable_new_keyframe_moves: bool,
    pub enable_custom_walk: bool,
    pub enable_sprint_arm_swing: bool,
    pub enable_fall_arm_animation: bool,
    pub sprint_arm_swing_intensity: f32,
    pub sprint_arm_swing_speed: f32,
    pub enable_freeze_shake: bool,
    pub enable_freeze_arm_overlay: bool,
    pub enable_mud: bool,
    pub enable_sweat: bool,
    pub enable_burn: bool,
    pub enable_particles: bool,
    pub enable_model_parts_glow: bool,
    pub enable_blur_glow_at_dark: bool,
    pub first_person_model_hide_enabled: bool,
    pub first_person_model_hide_pitch: f32,
    pub item_blacklist: Vec<String>,
    pub blacklist_apply_dual_handed: BTreeMap<String, bool>,
    pub animation_pack_selections: BTreeMap<String, String>,
    pub animation_pack_type_selections: BTreeMap<String, String>,
    pub mix_specific_force_override: BTreeMap<String, bool>,
    pub inspect_volume: Option<f32>,
    pub show_empty_offhand: Option<bool>,
    pub built_in_mod_support: Option<bool>,
    pub birthday_animations: Option<bool>,
    pub compat_defaults: Option<bool>,
    pub api_disabled_ids: Option<Vec<String>>,
}

impl Default for PunchyConfig {
    fn default() -> Self {
        Self {
            render_armor_arms_fp: true,
            // Declared false in Java; the Data constructor turns the
            // three compat flags on (see the module note).
            interactive_stuff_compat: true,
            spatial_gui_compat: true,
            bettercombat_compat: true,
            sword_blocking_compat: true,
            animation_speed: ANIMATION_SPEED_DEFAULT,
            enable_mod: true,
            enable_tuning: false,
            disable_resource_pack_model_parts: false,
            disable_arm_physics: false,
            disable_native_item_physics: false,
            disable_boat_minecart_raft_models: false,
            disable_piston_models: false,
            disable_chest_models: false,
            disable_enchanting_table_models: false,
            disable_boat_first_person_animations: false,
            disable_enhanced_fire_arm_effects: false,
            enable_crawl_animation: true,
            enable_climb_animation: true,
            enable_swim_animation: true,
            enable_elytra_flight_animation: true,
            enable_camera_animations: true,
            disable_new_keyframe_moves: true,
            enable_custom_walk: true,
            enable_sprint_arm_swing: true,
            enable_fall_arm_animation: true,
            sprint_arm_swing_intensity: SPRINT_ARM_SWING_INTENSITY_DEFAULT,
            sprint_arm_swing_speed: SPRINT_ARM_SWING_SPEED_DEFAULT,
            enable_freeze_shake: true,
            enable_freeze_arm_overlay: true,
            enable_mud: true,
            enable_sweat: true,
            enable_burn: true,
            enable_particles: true,
            enable_model_parts_glow: true,
            enable_blur_glow_at_dark: true,
            first_person_model_hide_enabled: true,
            first_person_model_hide_pitch: FIRSTPERSON_HIDE_PITCH_DEFAULT,
            item_blacklist: Vec::new(),
            blacklist_apply_dual_handed: BTreeMap::new(),
            animation_pack_selections: BTreeMap::new(),
            animation_pack_type_selections: BTreeMap::new(),
            mix_specific_force_override: BTreeMap::new(),
            inspect_volume: None,
            show_empty_offhand: None,
            built_in_mod_support: None,
            birthday_animations: None,
            compat_defaults: None,
            api_disabled_ids: None,
        }
    }
}

impl PunchyConfig {
    // -- Effective-value accessors (Java's static getters) -----------

    /// Java's `inspectVolume()`: unset/non-finite reads 1.0, else the
    /// value clamped to [0, 1].
    pub fn inspect_volume_effective(&self) -> f32 {
        match self.inspect_volume {
            Some(v) if v.is_finite() => v.clamp(0.0, 1.0),
            _ => 1.0,
        }
    }

    /// Java's `showEmptyOffhand()`.
    pub fn show_empty_offhand_effective(&self) -> bool {
        self.show_empty_offhand == Some(true)
    }

    /// Java's `builtInModSupport()`: only an explicit false turns it off.
    pub fn built_in_mod_support_effective(&self) -> bool {
        self.built_in_mod_support != Some(false)
    }

    /// Java's `birthdayAnimations()`.
    pub fn birthday_animations_effective(&self) -> bool {
        self.birthday_animations == Some(true)
    }

    /// Java's `isFirstPersonModelHideNever()`.
    pub fn first_person_model_hide_never(&self) -> bool {
        self.first_person_model_hide_pitch > FIRSTPERSON_HIDE_PITCH_NEVER_THRESHOLD
    }

    /// Java's `emptyHandVanilla()`: the air entry in the blacklist.
    pub fn empty_hand_vanilla(&self) -> bool {
        self.item_blacklist.iter().any(|e| e == "minecraft:air")
    }

    // -- Blacklist (Java's findBlacklistMatch / matchesBlacklistEntry) --

    /// The blacklist entry matching an item id (`namespace:path`), or
    /// None. Entries without a namespace match the namespace alone;
    /// `*`/`?` entries glob-match (Java converts them to a regex; the
    /// matcher here is the same glob semantics without regex).
    pub fn blacklist_match(&self, item_id: &str) -> Option<&str> {
        let key = item_id.to_ascii_lowercase();
        let namespace = key.split(':').next().unwrap_or("");
        self.item_blacklist
            .iter()
            .map(String::as_str)
            .find(|entry| blacklist_entry_matches(entry, &key, namespace))
    }

    pub fn is_item_blacklisted(&self, item_id: &str) -> bool {
        !item_id.is_empty() && self.blacklist_match(item_id).is_some()
    }

    /// Java's `isItemBlacklistDualHanded`: the *other* hand's item is
    /// blacklisted with its dual-handed flag set.
    pub fn is_blacklist_dual_handed(&self, item_id: &str) -> bool {
        match self.blacklist_match(item_id) {
            Some(entry) => self
                .blacklist_apply_dual_handed
                .get(entry)
                .copied()
                .unwrap_or(false),
            None => false,
        }
    }

    /// Java's `isHandBlacklisted(player, hand)`: the hand's own item is
    /// blacklisted, or the other hand's item is dual-handed blacklisted.
    pub fn is_hand_blacklisted(&self, hand_item: &str, other_item: &str) -> bool {
        self.is_item_blacklisted(hand_item) || self.is_blacklist_dual_handed(other_item)
    }

    // -- JSON (Gson shape: field names, nulls omitted by Gson) --------

    /// Java's `normalize`: clamps and tri-state collapsing, applied on
    /// load and before save.
    pub fn normalize(&mut self) {
        self.animation_speed = self
            .animation_speed
            .clamp(ANIMATION_SPEED_MIN, ANIMATION_SPEED_MAX);
        self.first_person_model_hide_pitch = self
            .first_person_model_hide_pitch
            .clamp(FIRSTPERSON_HIDE_PITCH_MIN, FIRSTPERSON_HIDE_PITCH_MAX);
        self.sprint_arm_swing_intensity = self.sprint_arm_swing_intensity.clamp(-1.0, 1.0);
        self.sprint_arm_swing_speed = self.sprint_arm_swing_speed.clamp(-1.0, 1.0);
        self.inspect_volume = match self.inspect_volume {
            Some(v) if v.is_finite() && v < 0.999 => Some(v.max(0.0)),
            _ => None,
        };
        if self.show_empty_offhand != Some(true) {
            self.show_empty_offhand = None;
        }
        if self.built_in_mod_support != Some(false) {
            self.built_in_mod_support = None;
        }
        if self.birthday_animations != Some(true) {
            self.birthday_animations = None;
        }
    }

    pub fn to_json(&self) -> String {
        let mut m = Map::new();
        let b = |m: &mut Map<String, Value>, k: &str, v: bool| {
            m.insert(k.to_string(), json!(v));
        };
        let f = |m: &mut Map<String, Value>, k: &str, v: f32| {
            m.insert(k.to_string(), json!(v));
        };
        b(&mut m, "renderArmorArmsFP", self.render_armor_arms_fp);
        b(
            &mut m,
            "interactiveStuffCompat",
            self.interactive_stuff_compat,
        );
        b(&mut m, "spatialGuiCompat", self.spatial_gui_compat);
        b(&mut m, "bettercombatCompat", self.bettercombat_compat);
        b(&mut m, "swordBlockingCompat", self.sword_blocking_compat);
        f(&mut m, "animationSpeed", self.animation_speed);
        b(&mut m, "enableMod", self.enable_mod);
        b(&mut m, "enableTuning", self.enable_tuning);
        b(
            &mut m,
            "disableResourcePackModelParts",
            self.disable_resource_pack_model_parts,
        );
        b(&mut m, "disableArmPhysics", self.disable_arm_physics);
        b(
            &mut m,
            "disableNativeItemPhysics",
            self.disable_native_item_physics,
        );
        b(
            &mut m,
            "disableBoatMinecartRaftModels",
            self.disable_boat_minecart_raft_models,
        );
        b(&mut m, "disablePistonModels", self.disable_piston_models);
        b(&mut m, "disableChestModels", self.disable_chest_models);
        b(
            &mut m,
            "disableEnchantingTableModels",
            self.disable_enchanting_table_models,
        );
        b(
            &mut m,
            "disableBoatFirstPersonAnimations",
            self.disable_boat_first_person_animations,
        );
        b(
            &mut m,
            "disableEnhancedFireArmEffects",
            self.disable_enhanced_fire_arm_effects,
        );
        b(&mut m, "enableCrawlAnimation", self.enable_crawl_animation);
        b(&mut m, "enableClimbAnimation", self.enable_climb_animation);
        b(&mut m, "enableSwimAnimation", self.enable_swim_animation);
        b(
            &mut m,
            "enableElytraFlightAnimation",
            self.enable_elytra_flight_animation,
        );
        b(
            &mut m,
            "enableCameraAnimations",
            self.enable_camera_animations,
        );
        b(
            &mut m,
            "disableNewKeyframeMoves",
            self.disable_new_keyframe_moves,
        );
        b(&mut m, "enableCustomWalk", self.enable_custom_walk);
        b(&mut m, "enableSprintArmSwing", self.enable_sprint_arm_swing);
        b(
            &mut m,
            "enableFallArmAnimation",
            self.enable_fall_arm_animation,
        );
        f(
            &mut m,
            "sprintArmSwingIntensity",
            self.sprint_arm_swing_intensity,
        );
        f(&mut m, "sprintArmSwingSpeed", self.sprint_arm_swing_speed);
        b(&mut m, "enableFreezeShake", self.enable_freeze_shake);
        b(
            &mut m,
            "enableFreezeArmOverlay",
            self.enable_freeze_arm_overlay,
        );
        b(&mut m, "enableMud", self.enable_mud);
        b(&mut m, "enableSweat", self.enable_sweat);
        b(&mut m, "enableBurn", self.enable_burn);
        b(&mut m, "enableParticles", self.enable_particles);
        b(&mut m, "enableModelPartsGlow", self.enable_model_parts_glow);
        b(
            &mut m,
            "enableBlurGlowAtDark",
            self.enable_blur_glow_at_dark,
        );
        b(
            &mut m,
            "firstPersonModelHideEnabled",
            self.first_person_model_hide_enabled,
        );
        f(
            &mut m,
            "firstPersonModelHidePitch",
            self.first_person_model_hide_pitch,
        );
        m.insert("itemBlacklist".to_string(), json!(self.item_blacklist));
        m.insert(
            "blacklistApplyDualHanded".to_string(),
            json!(self.blacklist_apply_dual_handed),
        );
        m.insert(
            "animationPackSelections".to_string(),
            json!(self.animation_pack_selections),
        );
        m.insert(
            "animationPackTypeSelections".to_string(),
            json!(self.animation_pack_type_selections),
        );
        m.insert(
            "mixSpecificForceOverride".to_string(),
            json!(self.mix_specific_force_override),
        );
        if let Some(v) = self.inspect_volume {
            m.insert("inspectVolume".to_string(), json!(v));
        }
        if let Some(v) = self.show_empty_offhand {
            m.insert("showEmptyOffhand".to_string(), json!(v));
        }
        if let Some(v) = self.built_in_mod_support {
            m.insert("builtInModSupport".to_string(), json!(v));
        }
        if let Some(v) = self.birthday_animations {
            m.insert("birthdayAnimations".to_string(), json!(v));
        }
        if let Some(v) = self.compat_defaults {
            m.insert("compatDefaults".to_string(), json!(v));
        }
        if let Some(v) = &self.api_disabled_ids {
            m.insert("apiDisabledIds".to_string(), json!(v));
        }
        serde_json::to_string_pretty(&Value::Object(m)).unwrap_or_else(|_| "{}".to_string())
    }

    /// Parse a config file's text; absent fields keep their defaults
    /// (Gson semantics). Returns the defaults on unparseable input.
    pub fn from_json(text: &str) -> Self {
        let mut cfg = Self::default();
        let Ok(value) = serde_json::from_str::<Value>(text) else {
            return cfg;
        };
        let Some(obj) = value.as_object() else {
            return cfg;
        };
        let b = |obj: &Map<String, Value>, k: &str| -> Option<bool> {
            obj.get(k).and_then(Value::as_bool)
        };
        let f = |obj: &Map<String, Value>, k: &str| -> Option<f32> {
            obj.get(k).and_then(Value::as_f64).map(|v| v as f32)
        };
        macro_rules! setb {
            ($field:ident, $key:expr) => {
                if let Some(v) = b(obj, $key) {
                    cfg.$field = v;
                }
            };
        }
        macro_rules! setf {
            ($field:ident, $key:expr) => {
                if let Some(v) = f(obj, $key) {
                    cfg.$field = v;
                }
            };
        }
        setb!(render_armor_arms_fp, "renderArmorArmsFP");
        setb!(interactive_stuff_compat, "interactiveStuffCompat");
        setb!(spatial_gui_compat, "spatialGuiCompat");
        if let Some(v) = b(obj, "bettercombatCompat")
            .or_else(|| b(obj, "BetterCombatCompat"))
            .or_else(|| b(obj, "betterCombatCompat"))
        {
            cfg.bettercombat_compat = v;
        }
        if let Some(v) = b(obj, "swordBlockingCompat")
            .or_else(|| b(obj, "SwordBlockingCompat"))
            .or_else(|| b(obj, "swordblockingCompat"))
        {
            cfg.sword_blocking_compat = v;
        }
        setf!(animation_speed, "animationSpeed");
        setb!(enable_mod, "enableMod");
        setb!(enable_tuning, "enableTuning");
        setb!(
            disable_resource_pack_model_parts,
            "disableResourcePackModelParts"
        );
        setb!(disable_arm_physics, "disableArmPhysics");
        setb!(disable_native_item_physics, "disableNativeItemPhysics");
        setb!(
            disable_boat_minecart_raft_models,
            "disableBoatMinecartRaftModels"
        );
        setb!(disable_piston_models, "disablePistonModels");
        setb!(disable_chest_models, "disableChestModels");
        setb!(
            disable_enchanting_table_models,
            "disableEnchantingTableModels"
        );
        setb!(
            disable_boat_first_person_animations,
            "disableBoatFirstPersonAnimations"
        );
        setb!(
            disable_enhanced_fire_arm_effects,
            "disableEnhancedFireArmEffects"
        );
        setb!(enable_crawl_animation, "enableCrawlAnimation");
        setb!(enable_climb_animation, "enableClimbAnimation");
        setb!(enable_swim_animation, "enableSwimAnimation");
        setb!(
            enable_elytra_flight_animation,
            "enableElytraFlightAnimation"
        );
        setb!(enable_camera_animations, "enableCameraAnimations");
        setb!(disable_new_keyframe_moves, "disableNewKeyframeMoves");
        setb!(enable_custom_walk, "enableCustomWalk");
        setb!(enable_sprint_arm_swing, "enableSprintArmSwing");
        setb!(enable_fall_arm_animation, "enableFallArmAnimation");
        setf!(sprint_arm_swing_intensity, "sprintArmSwingIntensity");
        setf!(sprint_arm_swing_speed, "sprintArmSwingSpeed");
        if let Some(v) = b(obj, "enableFreezeShake")
            .or_else(|| b(obj, "disableFreezeShake").map(|disabled| !disabled))
        {
            cfg.enable_freeze_shake = v;
        }
        if let Some(v) = b(obj, "enableFreezeArmOverlay")
            .or_else(|| b(obj, "disableFreezeArmOverlay").map(|disabled| !disabled))
        {
            cfg.enable_freeze_arm_overlay = v;
        }
        setb!(enable_mud, "enableMud");
        setb!(enable_sweat, "enableSweat");
        setb!(enable_burn, "enableBurn");
        setb!(enable_particles, "enableParticles");
        setb!(enable_model_parts_glow, "enableModelPartsGlow");
        setb!(enable_blur_glow_at_dark, "enableBlurGlowAtDark");
        setb!(
            first_person_model_hide_enabled,
            "firstPersonModelHideEnabled"
        );
        setf!(first_person_model_hide_pitch, "firstPersonModelHidePitch");
        if let Some(list) = obj.get("itemBlacklist").and_then(Value::as_array) {
            cfg.item_blacklist = list
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
        }
        let str_map = |obj: &Map<String, Value>, k: &str| -> Option<BTreeMap<String, String>> {
            obj.get(k).and_then(Value::as_object).map(|o| {
                o.iter()
                    .filter_map(|(kk, vv)| vv.as_str().map(|s| (kk.clone(), s.to_string())))
                    .collect()
            })
        };
        let bool_map = |obj: &Map<String, Value>, k: &str| -> Option<BTreeMap<String, bool>> {
            obj.get(k).and_then(Value::as_object).map(|o| {
                o.iter()
                    .filter_map(|(kk, vv)| vv.as_bool().map(|x| (kk.clone(), x)))
                    .collect()
            })
        };
        if let Some(v) = bool_map(obj, "blacklistApplyDualHanded") {
            cfg.blacklist_apply_dual_handed = v;
        }
        if let Some(v) = str_map(obj, "animationPackSelections") {
            cfg.animation_pack_selections = v;
        }
        if let Some(v) = str_map(obj, "animationPackTypeSelections") {
            cfg.animation_pack_type_selections = v;
        }
        if let Some(v) = bool_map(obj, "mixSpecificForceOverride") {
            cfg.mix_specific_force_override = v;
        }
        cfg.inspect_volume = f(obj, "inspectVolume");
        cfg.show_empty_offhand = b(obj, "showEmptyOffhand");
        cfg.built_in_mod_support = b(obj, "builtInModSupport");
        cfg.birthday_animations = b(obj, "birthdayAnimations");
        cfg.compat_defaults = b(obj, "compatDefaults");
        if let Some(list) = obj.get("apiDisabledIds").and_then(Value::as_array) {
            cfg.api_disabled_ids = Some(
                list.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect(),
            );
        }
        cfg.normalize();
        cfg
    }
}

/// Java's `matchesBlacklistEntry`.
fn blacklist_entry_matches(entry: &str, key: &str, namespace: &str) -> bool {
    let trimmed = entry.trim().to_ascii_lowercase();
    let s = trimmed.strip_suffix(':').unwrap_or(&trimmed);
    if s.is_empty() {
        return false;
    }
    let glob = s.contains('*') || s.contains('?');
    if s.contains(':') {
        if glob { glob_match(s, key) } else { key == s }
    } else if glob {
        glob_match(s, namespace)
    } else {
        namespace == s
    }
}

/// The `*`/`?` glob Java builds a regex from (`*` → any run, `?` → one
/// char), anchored at both ends.
pub fn glob_match(pattern: &str, value: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let v: Vec<char> = value.chars().collect();
    glob_at(&p, 0, &v, 0)
}

fn glob_at(p: &[char], mut pi: usize, v: &[char], mut vi: usize) -> bool {
    while pi < p.len() {
        match p[pi] {
            '*' => {
                // Collapse runs of stars; try every split.
                while pi < p.len() && p[pi] == '*' {
                    pi += 1;
                }
                if pi == p.len() {
                    return true;
                }
                for skip in 0..=(v.len() - vi) {
                    if glob_at(p, pi, v, vi + skip) {
                        return true;
                    }
                }
                return false;
            }
            '?' => {
                if vi >= v.len() {
                    return false;
                }
                pi += 1;
                vi += 1;
            }
            c => {
                if vi >= v.len() || v[vi] != c {
                    return false;
                }
                pi += 1;
                vi += 1;
            }
        }
    }
    vi == v.len()
}
