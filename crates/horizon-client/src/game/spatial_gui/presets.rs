//! Built-in and custom configuration presets (`PresetManager.java`).

use super::config::{EasingType, SpatialGuiConfig, ViewMode};
use super::lang;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// A named preset overriding a subset of `SpatialGuiConfig` fields.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PresetDefinition {
    #[serde(default)]
    pub fields: BTreeMap<String, serde_json::Value>,
}

/// Manages built-in and user-defined Spatial GUI presets.
#[derive(Clone, Debug, Default)]
pub struct PresetManager {
    pub custom: BTreeMap<String, PresetDefinition>,
}

impl PresetManager {
    pub const BUILTIN_IDS: [&'static str; 5] = [
        "default",
        "instant",
        "performance",
        "third_person_front",
        "time_pause",
    ];

    pub fn presets_path(game_dir: &Path) -> PathBuf {
        game_dir
            .join("config")
            .join("spatial-gui")
            .join("presets.json")
    }

    pub fn load(game_dir: &Path) -> Self {
        let path = Self::presets_path(game_dir);
        let custom = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<BTreeMap<String, PresetDefinition>>(&raw).ok())
            .unwrap_or_default();
        Self { custom }
    }

    pub fn all_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = Self::BUILTIN_IDS.iter().map(|s| (*s).to_owned()).collect();
        for k in self.custom.keys() {
            if !ids.contains(k) {
                ids.push(k.clone());
            }
        }
        ids
    }

    pub fn display_name(id: &str) -> String {
        let key = format!("spatial-gui.preset.{id}");
        let translated = lang::tr(&key);
        if translated == key {
            id.to_owned()
        } else {
            translated
        }
    }

    pub fn description(id: &str) -> String {
        let key = format!("spatial-gui.preset.{id}.desc");
        let translated = lang::tr(&key);
        if translated == key {
            String::new()
        } else {
            translated
        }
    }

    /// Applies a preset by ID to `config`, returning human-readable change lines.
    pub fn apply(&self, id: &str, config: &mut SpatialGuiConfig) -> Vec<String> {
        let mut changes = Vec::new();
        match id {
            "default" => {
                let fresh = SpatialGuiConfig {
                    editor_intro_seen: config.editor_intro_seen,
                    profile_picker_tip_seen: config.profile_picker_tip_seen,
                    jei_alignment_checked: config.jei_alignment_checked,
                    ..SpatialGuiConfig::default()
                };
                *config = fresh;
                changes.push(lang::tr("spatial-gui.preset.default.desc"));
            }
            "instant" => {
                config.open_animation_duration_ms = 0;
                config.animate_close = false;
                config.close_animation_duration_ms = 0;
                config.transition_duration_ms = 0;
                config.fov_transition_duration_ms = 0;
                config.open_animation_easing = EasingType::Linear;
                config.transition_easing = EasingType::Linear;
                changes.push("open_animation_duration_ms -> 0".to_owned());
                changes.push("animate_close -> false".to_owned());
                changes.push("transition_duration_ms -> 0".to_owned());
                changes.push("fov_transition_duration_ms -> 0".to_owned());
            }
            "performance" => {
                config.render_scale_percent = 50;
                config.use_linear_filtering = false;
                config.use_anisotropic_filtering = false;
                config.blur_world_background = false;
                config.drop_shadow_enabled = false;
                config.lighting_enabled = false;
                changes.push("render_scale_percent -> 50%".to_owned());
                changes.push("blur_world_background -> false".to_owned());
                changes.push("drop_shadow_enabled -> false".to_owned());
                changes.push("lighting_enabled -> false".to_owned());
            }
            "third_person_front" => {
                config.view_mode = ViewMode::ThirdPerson;
                config.third_person_front_special_case = true;
                config.camera_yaw_offset = 180.0;
                config.camera_pitch_offset = 0.0;
                config.camera_side_offset = 0.0;
                config.camera_distance = 2.0;
                changes.push("camera_yaw_offset -> 180.0".to_owned());
                changes.push("third_person_front_special_case -> true".to_owned());
            }
            "time_pause" => {
                config.pause_game_in_singleplayer = true;
                changes.push("pause_game_in_singleplayer -> true".to_owned());
            }
            other => {
                if let Some(def) = self.custom.get(other)
                    && let Ok(mut val) = serde_json::to_value(&*config)
                    && let Some(obj) = val.as_object_mut()
                {
                    for (k, v) in &def.fields {
                        obj.insert(k.clone(), v.clone());
                        changes.push(format!("{k} -> {v}"));
                    }
                    if let Ok(updated) = serde_json::from_value::<SpatialGuiConfig>(val) {
                        *config = updated;
                    }
                }
            }
        }
        config.active_preset = Some(id.to_owned());
        config.clamp();
        changes
    }
}
