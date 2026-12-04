//! Spatial GUI layout profiles and per-screen profile resolution
//! (`ConfigProfiles.java` + `ConfigManager.java`).

use super::config::{SpatialGuiConfig, ViewMode};
use super::lang;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

/// Layout & camera fields stored per profile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub view_mode: ViewMode,
    pub screen_distance: f32,
    pub screen_scale: f32,
    pub screen_side_offset: f32,
    pub screen_height_offset: f32,
    pub screen_yaw_offset: f32,
    pub screen_pitch_offset: f32,
    pub third_person_curved_screen_enabled: bool,
    pub third_person_curved_screen_arc_degrees: f32,
    pub first_person_screen_distance: f32,
    pub first_person_screen_scale: f32,
    pub first_person_screen_side_offset: f32,
    pub first_person_screen_height_offset: f32,
    pub first_person_screen_yaw_offset: f32,
    pub first_person_screen_pitch_offset: f32,
    pub first_person_curved_screen_enabled: bool,
    pub first_person_curved_screen_arc_degrees: f32,
    pub camera_yaw_offset: f32,
    pub camera_pitch_offset: f32,
    pub camera_distance: f32,
    pub camera_side_offset: f32,
    pub camera_height_offset: f32,
}

impl Default for Profile {
    fn default() -> Self {
        Self::from_config(&SpatialGuiConfig::default())
    }
}

impl Profile {
    pub fn from_config(cfg: &SpatialGuiConfig) -> Self {
        Self {
            view_mode: cfg.view_mode,
            screen_distance: cfg.screen_distance,
            screen_scale: cfg.screen_scale,
            screen_side_offset: cfg.screen_side_offset,
            screen_height_offset: cfg.screen_height_offset,
            screen_yaw_offset: cfg.screen_yaw_offset,
            screen_pitch_offset: cfg.screen_pitch_offset,
            third_person_curved_screen_enabled: cfg.third_person_curved_screen_enabled,
            third_person_curved_screen_arc_degrees: cfg.third_person_curved_screen_arc_degrees,
            first_person_screen_distance: cfg.first_person_screen_distance,
            first_person_screen_scale: cfg.first_person_screen_scale,
            first_person_screen_side_offset: cfg.first_person_screen_side_offset,
            first_person_screen_height_offset: cfg.first_person_screen_height_offset,
            first_person_screen_yaw_offset: cfg.first_person_screen_yaw_offset,
            first_person_screen_pitch_offset: cfg.first_person_screen_pitch_offset,
            first_person_curved_screen_enabled: cfg.first_person_curved_screen_enabled,
            first_person_curved_screen_arc_degrees: cfg.first_person_curved_screen_arc_degrees,
            camera_yaw_offset: cfg.camera_yaw_offset,
            camera_pitch_offset: cfg.camera_pitch_offset,
            camera_distance: cfg.camera_distance,
            camera_side_offset: cfg.camera_side_offset,
            camera_height_offset: cfg.camera_height_offset,
        }
    }

    pub fn apply_to(&self, cfg: &mut SpatialGuiConfig) {
        cfg.view_mode = self.view_mode;
        cfg.screen_distance = self.screen_distance;
        cfg.screen_scale = self.screen_scale;
        cfg.screen_side_offset = self.screen_side_offset;
        cfg.screen_height_offset = self.screen_height_offset;
        cfg.screen_yaw_offset = self.screen_yaw_offset;
        cfg.screen_pitch_offset = self.screen_pitch_offset;
        cfg.third_person_curved_screen_enabled = self.third_person_curved_screen_enabled;
        cfg.third_person_curved_screen_arc_degrees = self.third_person_curved_screen_arc_degrees;
        cfg.first_person_screen_distance = self.first_person_screen_distance;
        cfg.first_person_screen_scale = self.first_person_screen_scale;
        cfg.first_person_screen_side_offset = self.first_person_screen_side_offset;
        cfg.first_person_screen_height_offset = self.first_person_screen_height_offset;
        cfg.first_person_screen_yaw_offset = self.first_person_screen_yaw_offset;
        cfg.first_person_screen_pitch_offset = self.first_person_screen_pitch_offset;
        cfg.first_person_curved_screen_enabled = self.first_person_curved_screen_enabled;
        cfg.first_person_curved_screen_arc_degrees = self.first_person_curved_screen_arc_degrees;
        cfg.camera_yaw_offset = self.camera_yaw_offset;
        cfg.camera_pitch_offset = self.camera_pitch_offset;
        cfg.camera_distance = self.camera_distance;
        cfg.camera_side_offset = self.camera_side_offset;
        cfg.camera_height_offset = self.camera_height_offset;
        cfg.clamp();
    }
}

/// Copies only the profile-managed layout fields from `src` into `dst`.
pub fn copy_profile_settings(src: &SpatialGuiConfig, dst: &mut SpatialGuiConfig) {
    Profile::from_config(src).apply_to(dst);
}

/// Screen-to-profile assignment rules (`screen_id -> profile_name`, plus `#inventory`, `#containers`, `#pause`, `#all`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    pub screen_profiles: BTreeMap<String, String>,
}

/// Stored profiles and assignment rules (`config/spatial-gui/profiles.json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConfigProfiles {
    pub linked: Option<String>,
    pub profiles: BTreeMap<String, Profile>,
    pub rules: Rules,
}

impl Default for ConfigProfiles {
    fn default() -> Self {
        let mut profiles = BTreeMap::new();
        profiles.insert("Default".to_owned(), Profile::default());
        Self {
            linked: Some("Default".to_owned()),
            profiles,
            rules: Rules::default(),
        }
    }
}

impl ConfigProfiles {
    pub fn names(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }

    pub fn linked(&self) -> Option<&str> {
        self.linked.as_deref()
    }

    pub fn set_linked(&mut self, name: Option<String>) {
        self.linked = name;
    }

    pub fn add_default_if_missing(&mut self, base: &SpatialGuiConfig) {
        if self.profiles.is_empty() {
            self.profiles
                .insert("Default".to_owned(), Profile::from_config(base));
            self.linked = Some("Default".to_owned());
        } else if self
            .linked
            .as_ref()
            .is_none_or(|n| !self.profiles.contains_key(n))
        {
            self.linked = self.profiles.keys().next().cloned();
        }
    }

    pub fn add_next(&mut self, base: &SpatialGuiConfig) -> String {
        let mut idx = self.profiles.len() + 1;
        loop {
            let candidate = format!("Profile {idx}");
            if !self.profiles.contains_key(&candidate) {
                self.profiles
                    .insert(candidate.clone(), Profile::from_config(base));
                return candidate;
            }
            idx += 1;
        }
    }

    pub fn rename(&mut self, old_name: &str, new_name: &str) -> bool {
        let trimmed = new_name.trim();
        if trimmed.is_empty()
            || trimmed == old_name
            || self.profiles.contains_key(trimmed)
            || !self.profiles.contains_key(old_name)
        {
            return false;
        }
        if let Some(profile) = self.profiles.remove(old_name) {
            self.profiles.insert(trimmed.to_owned(), profile);
            if self.linked.as_deref() == Some(old_name) {
                self.linked = Some(trimmed.to_owned());
            }
            for assigned in self.rules.screen_profiles.values_mut() {
                if assigned == old_name {
                    *assigned = trimmed.to_owned();
                }
            }
            return true;
        }
        false
    }

    pub fn remove(&mut self, name: &str) -> bool {
        if self.profiles.len() <= 1 || self.linked.as_deref() == Some(name) {
            return false;
        }
        if self.profiles.remove(name).is_some() {
            self.rules.screen_profiles.retain(|_, v| v != name);
            true
        } else {
            false
        }
    }

    pub fn refresh_profile(&mut self, name: &str, cfg: &SpatialGuiConfig) {
        if let Some(p) = self.profiles.get_mut(name) {
            *p = Profile::from_config(cfg);
        }
    }

    pub fn get_screen_profile(&self, screen_id: &str) -> Option<&str> {
        self.rules
            .screen_profiles
            .get(screen_id)
            .map(String::as_str)
    }

    pub fn set_screen_profile(&mut self, screen_id: &str, profile: Option<&str>) {
        match profile {
            Some(p) => {
                self.rules
                    .screen_profiles
                    .insert(screen_id.to_owned(), p.to_owned());
            }
            None => {
                self.rules.screen_profiles.remove(screen_id);
            }
        }
    }

    /// Resolves the profile name for a screen ID, checking exact ID then group tags.
    pub fn resolve_profile_name(&self, screen_id: &str) -> Option<&str> {
        if let Some(p) = self.rules.screen_profiles.get(screen_id) {
            return Some(p.as_str());
        }
        let tag = screen_group_tag(screen_id);
        if let Some(tag) = tag
            && let Some(p) = self.rules.screen_profiles.get(tag)
        {
            return Some(p.as_str());
        }
        if let Some(p) = self.rules.screen_profiles.get("#all") {
            return Some(p.as_str());
        }
        self.linked.as_deref()
    }

    /// Builds a `SpatialGuiConfig` with `profile_name` applied over `base`.
    pub fn get_profile_config(
        &self,
        profile_name: &str,
        base: &SpatialGuiConfig,
    ) -> Option<SpatialGuiConfig> {
        let profile = self.profiles.get(profile_name)?;
        let mut out = base.clone();
        profile.apply_to(&mut out);
        Some(out)
    }
}

fn screen_group_tag(screen_id: &str) -> Option<&'static str> {
    match screen_id {
        "inventory" | "creative" => Some("#inventory"),
        "paused" => Some("#pause"),
        "container" | "crafting" | "furnace" | "blast_furnace" | "smoker" | "anvil"
        | "enchantment" | "brewing_stand" | "beacon" | "hopper" | "dispenser" | "dropper"
        | "shulker_box" | "grindstone" | "stonecutter" | "loom" | "cartography_table"
        | "smithing_table" | "merchant" | "horse_inventory" | "crafter" => Some("#containers"),
        _ => None,
    }
}

/// Manages `ConfigProfiles`, per-screen cached configs, and active editor config override.
#[derive(Clone, Debug, Default)]
pub struct ConfigManager {
    pub profiles: ConfigProfiles,
    pub editor_config: Option<SpatialGuiConfig>,
    screen_cache: HashMap<String, SpatialGuiConfig>,
}

impl ConfigManager {
    pub fn profiles_path(game_dir: &Path) -> PathBuf {
        game_dir
            .join("config")
            .join("spatial-gui")
            .join("profiles.json")
    }

    pub fn load(game_dir: &Path, base: &SpatialGuiConfig) -> Self {
        let path = Self::profiles_path(game_dir);
        let mut profiles = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<ConfigProfiles>(&raw).ok())
            .unwrap_or_default();
        profiles.add_default_if_missing(base);
        Self {
            profiles,
            editor_config: None,
            screen_cache: HashMap::new(),
        }
    }

    pub fn save_profiles(&mut self, game_dir: &Path) {
        self.screen_cache.clear();
        let path = Self::profiles_path(game_dir);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.profiles) {
            let _ = fs::write(path, json);
        }
    }

    pub fn reload(&mut self, game_dir: &Path, base: &SpatialGuiConfig) -> String {
        self.profiles = Self::load(game_dir, base).profiles;
        self.screen_cache.clear();
        lang::tr("spatial-gui.message.profiles_reloaded")
    }

    pub fn invalidate_cache(&mut self) {
        self.screen_cache.clear();
    }

    /// Returns the active config: `editor_config` if editing, otherwise the resolved per-screen
    /// profile (if `screen_id` is given) or `base`.
    pub fn config_for_screen<'a>(
        &'a mut self,
        base: &'a SpatialGuiConfig,
        screen_id: Option<&str>,
    ) -> &'a SpatialGuiConfig {
        if let Some(ref editor) = self.editor_config {
            return editor;
        }
        let Some(id) = screen_id else {
            return base;
        };
        if !self.screen_cache.contains_key(id) {
            let resolved = self
                .profiles
                .resolve_profile_name(id)
                .and_then(|name| self.profiles.get_profile_config(name, base))
                .unwrap_or_else(|| base.clone());
            self.screen_cache.insert(id.to_owned(), resolved);
        }
        self.screen_cache.get(id).unwrap_or(base)
    }
}
