//! Full `SpatialGUIConfig` schema, defaults, enums, and JSON persistence.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// View mode for Spatial GUI when a screen is open.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    #[default]
    ThirdPerson,
    FirstPerson,
}

impl ViewMode {
    pub fn cycle(self) -> Self {
        match self {
            Self::ThirdPerson => Self::FirstPerson,
            Self::FirstPerson => Self::ThirdPerson,
        }
    }

    pub fn translation_key(self) -> &'static str {
        match self {
            Self::ThirdPerson => "spatial-gui.view_mode.third_person",
            Self::FirstPerson => "spatial-gui.view_mode.first_person",
        }
    }
}

/// World post-processing shader effect applied behind the spatial screen.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldEffect {
    Dark,
    Desaturate,
    Dim,
    Grayscale,
    Pixelate,
    #[default]
    None,
}

impl WorldEffect {
    pub const ALL: [Self; 6] = [
        Self::None,
        Self::Dim,
        Self::Dark,
        Self::Desaturate,
        Self::Grayscale,
        Self::Pixelate,
    ];

    pub fn cycle(self) -> Self {
        let idx = Self::ALL.iter().position(|&v| v == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    /// Mojang-style post-chain identifier when supported, or `None` for none/built-in dim.
    pub fn chain_id(self) -> Option<&'static str> {
        match self {
            Self::Dark => Some("spatial_gui:dark"),
            Self::Desaturate => Some("spatial_gui:desaturate"),
            Self::Dim => Some("spatial_gui:dim"),
            Self::Grayscale => Some("spatial_gui:grayscale"),
            Self::Pixelate => Some("spatial_gui:pixelate"),
            Self::None => None,
        }
    }

    pub fn translation_key(self) -> &'static str {
        match self {
            Self::Dark => "spatial-gui.world_effect.dark",
            Self::Desaturate => "spatial-gui.world_effect.desaturate",
            Self::Dim => "spatial-gui.world_effect.dim",
            Self::Grayscale => "spatial-gui.world_effect.grayscale",
            Self::Pixelate => "spatial-gui.world_effect.pixelate",
            Self::None => "spatial-gui.world_effect.none",
        }
    }
}

/// Easing curve for open/close animations.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EasingType {
    Linear,
    #[default]
    EaseOutCubic,
    EaseInOutCubic,
    EaseOutBack,
    EaseOutQuad,
    EaseOutExpo,
    EaseOutBounce,
}

impl EasingType {
    pub const ALL: [Self; 7] = [
        Self::Linear,
        Self::EaseOutCubic,
        Self::EaseInOutCubic,
        Self::EaseOutBack,
        Self::EaseOutQuad,
        Self::EaseOutExpo,
        Self::EaseOutBounce,
    ];

    pub fn cycle(self) -> Self {
        let idx = Self::ALL.iter().position(|&v| v == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn translation_key(self) -> &'static str {
        match self {
            Self::Linear => "spatial-gui.easing.linear",
            Self::EaseOutCubic => "spatial-gui.easing.ease_out_cubic",
            Self::EaseInOutCubic => "spatial-gui.easing.ease_in_out_cubic",
            Self::EaseOutBack => "spatial-gui.easing.ease_out_back",
            Self::EaseOutQuad => "spatial-gui.easing.ease_out_quad",
            Self::EaseOutExpo => "spatial-gui.easing.ease_out_expo",
            Self::EaseOutBounce => "spatial-gui.easing.ease_out_bounce",
        }
    }
}

/// FOV override mode while a spatial screen is open.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FovOverrideMode {
    Fixed,
    #[default]
    Percentage,
}

impl FovOverrideMode {
    pub fn cycle(self) -> Self {
        match self {
            Self::Fixed => Self::Percentage,
            Self::Percentage => Self::Fixed,
        }
    }

    pub fn translation_key(self) -> &'static str {
        match self {
            Self::Fixed => "spatial-gui.fov_override_mode.fixed",
            Self::Percentage => "spatial-gui.fov_override_mode.percentage",
        }
    }
}

/// Full configuration for Spatial GUI matching upstream `SpatialGUIConfig.java`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpatialGuiConfig {
    // General
    pub enabled: bool,
    pub view_mode: ViewMode,
    pub pause_game_in_singleplayer: bool,
    pub hide_hud: bool,
    pub hide_hotbar: bool,
    pub override_gui_scale: bool,
    pub custom_gui_scale: i32,
    pub ignore_world_in_chat: bool,

    // Screens
    pub enabled_screens: Vec<String>,
    pub disabled_screens: Vec<String>,
    pub default_enable_screens: bool,
    pub enable_for_pause_screen: bool,
    pub enable_for_chat_screen: bool,
    pub enable_for_inventory_screen: bool,
    pub enable_for_creative_screen: bool,
    pub enable_for_container_screens: bool,
    pub enable_for_modded_screens: bool,
    pub enable_for_config_screens: bool,
    pub force_enable_all_screens: bool,

    // Appearance
    pub screen_alpha: f32,
    pub render_scale_percent: u32,
    pub use_linear_filtering: bool,
    pub use_anisotropic_filtering: bool,
    pub disable_background_blur: bool,
    pub blur_world_background: bool,
    pub world_blur_strength: i32,
    pub world_effect: WorldEffect,
    pub disable_screen_dimming: bool,
    pub depth_test: bool,
    pub drop_shadow_enabled: bool,
    pub drop_shadow_opacity: f32,
    pub drop_shadow_x_offset: f32,
    pub drop_shadow_y_offset: f32,
    pub drop_shadow_blur: f32,
    pub lighting_enabled: bool,
    pub lighting_strength: f32,
    pub recipe_book_shrink_factor: f32,
    pub recipe_viewer_scale_multiplier: f32,

    // Third Person
    pub screen_distance: f32,
    pub screen_scale: f32,
    pub screen_side_offset: f32,
    pub screen_height_offset: f32,
    pub screen_yaw_offset: f32,
    pub screen_pitch_offset: f32,
    pub third_person_curved_screen_enabled: bool,
    pub third_person_curved_screen_arc_degrees: f32,
    pub camera_yaw_offset: f32,
    pub camera_pitch_offset: f32,
    pub camera_distance: f32,
    pub camera_side_offset: f32,
    pub camera_height_offset: f32,
    pub mirror_third_person: bool,
    pub third_person_mouse_sensitivity_yaw: f32,
    pub third_person_mouse_sensitivity_pitch: f32,
    pub auto_fov_distance: bool,
    pub auto_fov_distance_strength: f32,
    pub auto_fov_side_offset: bool,
    pub auto_fov_side_offset_strength: f32,
    pub camera_collision_enabled: bool,
    pub render_player_in_front: bool,
    pub screen_over_player_alpha: f32,
    pub third_person_front_special_case: bool,
    pub third_person_front_fallback: bool,
    pub blocked_camera_fallback: bool,

    // First Person
    pub first_person_screen_distance: f32,
    pub first_person_screen_scale: f32,
    pub first_person_screen_side_offset: f32,
    pub first_person_screen_height_offset: f32,
    pub first_person_screen_yaw_offset: f32,
    pub first_person_screen_pitch_offset: f32,
    pub first_person_curved_screen_enabled: bool,
    pub first_person_curved_screen_arc_degrees: f32,
    pub first_person_mouse_sensitivity_yaw: f32,
    pub first_person_mouse_sensitivity_pitch: f32,
    /// Max pitch (degrees) the first-person screen may tilt; matches Java `firstPersonPitchClamp`.
    pub first_person_pitch_clamp: f32,
    pub disable_first_person_parallax: bool,
    pub anchor_rotation_in_first_person: bool,
    pub hand_poke_animation: bool,
    pub use_crosshair_for_first_person: bool,
    pub first_person_screen_follow_pitch: bool,
    pub first_person_screen_follow_yaw: bool,

    // Animations
    pub open_animation_duration_ms: u64,
    pub open_animation_easing: EasingType,
    pub animate_close: bool,
    pub close_animation_duration_ms: u64,
    pub transition_duration_ms: u64,
    pub transition_easing: EasingType,
    pub transition_skip_percentage: u32,
    pub animate_body_rotation: bool,

    // FOV
    pub override_fov: bool,
    pub fov_override_mode: FovOverrideMode,
    pub target_fov: f32,
    pub target_fov_percent: f32,
    pub fov_transition_duration_ms: u64,

    // Persistent UI state
    pub config_version: u32,
    pub active_preset: Option<String>,
    pub editor_intro_seen: bool,
    pub profile_picker_tip_seen: bool,
    pub jei_alignment_checked: bool,
}

impl Default for SpatialGuiConfig {
    fn default() -> Self {
        Self {
            // General
            // Disabled by default on this fork: the 3D GUI native mod
            // (gui3d) owns the 3D inventory; the built-in spatial GUI
            // stays off unless a user turns it on in settings.
            enabled: false,
            view_mode: ViewMode::FirstPerson,
            pause_game_in_singleplayer: false,
            hide_hud: true,
            hide_hotbar: false,
            override_gui_scale: false,
            custom_gui_scale: 3,
            ignore_world_in_chat: true,

            // Screens
            enabled_screens: default_enabled_screens(),
            disabled_screens: Vec::new(),
            default_enable_screens: false,
            enable_for_pause_screen: false,
            enable_for_chat_screen: false,
            enable_for_inventory_screen: true,
            enable_for_creative_screen: true,
            enable_for_container_screens: true,
            enable_for_modded_screens: false,
            enable_for_config_screens: false,
            force_enable_all_screens: false,

            // Appearance
            screen_alpha: 1.0,
            render_scale_percent: 100,
            use_linear_filtering: false,
            use_anisotropic_filtering: false,
            disable_background_blur: true,
            blur_world_background: false,
            world_blur_strength: 5,
            world_effect: WorldEffect::None,
            disable_screen_dimming: true,
            depth_test: true,
            drop_shadow_enabled: false,
            drop_shadow_opacity: 0.4,
            drop_shadow_x_offset: 0.0,
            drop_shadow_y_offset: 0.0,
            drop_shadow_blur: 0.0,
            lighting_enabled: true,
            lighting_strength: 0.5,
            recipe_book_shrink_factor: 0.25,
            recipe_viewer_scale_multiplier: 1.0,

            // Third Person
            screen_distance: 2.0,
            screen_scale: 0.9,
            screen_side_offset: 0.0,
            screen_height_offset: 0.0,
            screen_yaw_offset: 0.0,
            screen_pitch_offset: 0.0,
            third_person_curved_screen_enabled: true,
            third_person_curved_screen_arc_degrees: 50.0,
            camera_yaw_offset: 0.0,
            camera_pitch_offset: 10.0,
            camera_distance: 1.6,
            camera_side_offset: -1.2,
            camera_height_offset: 1.5,
            mirror_third_person: false,
            third_person_mouse_sensitivity_yaw: 0.1,
            third_person_mouse_sensitivity_pitch: 0.03,
            auto_fov_distance: true,
            auto_fov_distance_strength: 0.65,
            auto_fov_side_offset: true,
            auto_fov_side_offset_strength: 0.175,
            camera_collision_enabled: true,
            render_player_in_front: false,
            screen_over_player_alpha: 0.25,
            third_person_front_special_case: false,
            third_person_front_fallback: false,
            blocked_camera_fallback: true,

            // First Person
            first_person_screen_distance: 1.5,
            first_person_screen_scale: 1.8,
            first_person_screen_side_offset: 0.0,
            first_person_screen_height_offset: 0.0,
            first_person_screen_yaw_offset: 0.0,
            first_person_screen_pitch_offset: 0.0,
            first_person_curved_screen_enabled: false,
            first_person_curved_screen_arc_degrees: 30.0,
            first_person_mouse_sensitivity_yaw: 0.4,
            first_person_mouse_sensitivity_pitch: 0.12,
            first_person_pitch_clamp: 40.0,
            disable_first_person_parallax: false,
            anchor_rotation_in_first_person: false,
            hand_poke_animation: true,
            use_crosshair_for_first_person: false,
            first_person_screen_follow_pitch: false,
            first_person_screen_follow_yaw: false,

            // Animations
            open_animation_duration_ms: 250,
            open_animation_easing: EasingType::EaseOutBack,
            animate_close: true,
            close_animation_duration_ms: 200,
            transition_duration_ms: 400,
            transition_easing: EasingType::EaseOutCubic,
            transition_skip_percentage: 0,
            animate_body_rotation: true,

            // FOV
            override_fov: true,
            fov_override_mode: FovOverrideMode::Percentage,
            target_fov: 70.0,
            target_fov_percent: 100.0,
            fov_transition_duration_ms: 400,

            // State
            config_version: 4,
            active_preset: None,
            editor_intro_seen: false,
            profile_picker_tip_seen: false,
            jei_alignment_checked: false,
        }
    }
}

impl SpatialGuiConfig {
    /// Returns the effective GUI scale override, if enabled.
    pub fn effective_gui_scale(&self) -> Option<i32> {
        self.override_gui_scale
            .then(|| self.custom_gui_scale.clamp(1, 6))
    }

    /// Returns the effective target FOV given the player's normal FOV.
    pub fn effective_target_fov(&self, base_fov: f32) -> f32 {
        match self.fov_override_mode {
            FovOverrideMode::Fixed => self.target_fov.clamp(30.0, 120.0),
            FovOverrideMode::Percentage => {
                (base_fov * (self.target_fov_percent / 100.0)).clamp(30.0, 120.0)
            }
        }
    }

    /// Clamps numeric fields to valid upstream ranges.
    pub fn clamp(&mut self) {
        self.custom_gui_scale = self.custom_gui_scale.clamp(1, 6);
        self.screen_alpha = self.screen_alpha.clamp(0.05, 1.0);
        self.render_scale_percent = self.render_scale_percent.clamp(25, 100);
        self.world_blur_strength = self.world_blur_strength.clamp(1, 10);
        self.drop_shadow_opacity = self.drop_shadow_opacity.clamp(0.0, 1.0);
        self.drop_shadow_x_offset = self.drop_shadow_x_offset.clamp(-1.0, 1.0);
        self.drop_shadow_y_offset = self.drop_shadow_y_offset.clamp(-1.0, 1.0);
        self.drop_shadow_blur = self.drop_shadow_blur.clamp(0.0, 0.5);
        self.lighting_strength = self.lighting_strength.clamp(0.0, 1.0);
        self.recipe_book_shrink_factor = self.recipe_book_shrink_factor.clamp(0.0, 0.75);
        self.recipe_viewer_scale_multiplier = self.recipe_viewer_scale_multiplier.clamp(0.25, 2.0);
        self.screen_distance = self.screen_distance.clamp(0.4, 8.0);
        self.screen_scale = self.screen_scale.clamp(0.2, 4.0);
        self.screen_side_offset = self.screen_side_offset.clamp(-5.0, 5.0);
        self.screen_height_offset = self.screen_height_offset.clamp(-5.0, 5.0);
        self.screen_yaw_offset = self.screen_yaw_offset.clamp(-180.0, 180.0);
        self.screen_pitch_offset = self.screen_pitch_offset.clamp(-90.0, 90.0);
        self.third_person_curved_screen_arc_degrees = self
            .third_person_curved_screen_arc_degrees
            .clamp(-180.0, 180.0);
        self.camera_yaw_offset = self.camera_yaw_offset.clamp(-180.0, 180.0);
        self.camera_pitch_offset = self.camera_pitch_offset.clamp(-89.0, 89.0);
        self.camera_distance = self.camera_distance.clamp(0.3, 8.0);
        self.camera_side_offset = self.camera_side_offset.clamp(-5.0, 5.0);
        self.camera_height_offset = self.camera_height_offset.clamp(-3.0, 3.0);
        self.third_person_mouse_sensitivity_yaw =
            self.third_person_mouse_sensitivity_yaw.clamp(0.0, 30.0);
        self.third_person_mouse_sensitivity_pitch =
            self.third_person_mouse_sensitivity_pitch.clamp(0.0, 30.0);
        self.auto_fov_distance_strength = self.auto_fov_distance_strength.clamp(0.0, 2.0);
        self.auto_fov_side_offset_strength = self.auto_fov_side_offset_strength.clamp(0.0, 2.0);
        self.screen_over_player_alpha = self.screen_over_player_alpha.clamp(0.0, 1.0);
        self.first_person_screen_distance = self.first_person_screen_distance.clamp(0.4, 8.0);
        self.first_person_screen_scale = self.first_person_screen_scale.clamp(0.2, 4.0);
        self.first_person_screen_side_offset =
            self.first_person_screen_side_offset.clamp(-5.0, 5.0);
        self.first_person_screen_height_offset =
            self.first_person_screen_height_offset.clamp(-5.0, 5.0);
        self.first_person_screen_yaw_offset =
            self.first_person_screen_yaw_offset.clamp(-180.0, 180.0);
        self.first_person_screen_pitch_offset =
            self.first_person_screen_pitch_offset.clamp(-90.0, 90.0);
        self.first_person_curved_screen_arc_degrees = self
            .first_person_curved_screen_arc_degrees
            .clamp(-180.0, 180.0);
        self.first_person_mouse_sensitivity_yaw =
            self.first_person_mouse_sensitivity_yaw.clamp(0.0, 30.0);
        self.first_person_mouse_sensitivity_pitch =
            self.first_person_mouse_sensitivity_pitch.clamp(0.0, 30.0);
        self.first_person_pitch_clamp = self.first_person_pitch_clamp.clamp(0.0, 90.0);
        self.open_animation_duration_ms = self.open_animation_duration_ms.min(2000);
        self.close_animation_duration_ms = self.close_animation_duration_ms.min(2000);
        self.transition_duration_ms = self.transition_duration_ms.min(2000);
        self.transition_skip_percentage = self.transition_skip_percentage.min(90);
        self.target_fov = self.target_fov.clamp(30.0, 120.0);
        self.target_fov_percent = self.target_fov_percent.clamp(30.0, 200.0);
        self.fov_transition_duration_ms = self.fov_transition_duration_ms.min(2000);
    }

    pub fn config_path(game_dir: &Path) -> PathBuf {
        game_dir.join("config").join("spatial_gui.json")
    }

    pub fn load(game_dir: &Path) -> Self {
        let path = Self::config_path(game_dir);
        let mut cfg = fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Self>(&raw).ok())
            .unwrap_or_default();
        if cfg.config_version < 2 {
            if (cfg.camera_yaw_offset - 135.0).abs() < 0.01 {
                cfg.camera_yaw_offset = 0.0;
                cfg.camera_pitch_offset = 10.0;
                cfg.camera_side_offset = -1.2;
                cfg.camera_height_offset = 1.5;
            }
            cfg.view_mode = ViewMode::FirstPerson;
            cfg.use_crosshair_for_first_person = true;
            cfg.config_version = 2;
            cfg.save(game_dir);
        }
        if cfg.config_version < 3 {
            // v2 Rust builds defaulted parallax sensitivity to 5.0 (Java: 0.4 / 0.12) and made the
            // screen chase the live view direction, which threw the first-person view sideways.
            if cfg.first_person_mouse_sensitivity_yaw > 2.0 {
                cfg.first_person_mouse_sensitivity_yaw = 0.4;
            }
            if cfg.first_person_mouse_sensitivity_pitch > 2.0 {
                cfg.first_person_mouse_sensitivity_pitch = 0.12;
            }
            if cfg.third_person_mouse_sensitivity_yaw > 2.0 {
                cfg.third_person_mouse_sensitivity_yaw = 0.1;
            }
            if cfg.third_person_mouse_sensitivity_pitch > 2.0 {
                cfg.third_person_mouse_sensitivity_pitch = 0.03;
            }
            cfg.first_person_screen_follow_yaw = false;
            cfg.first_person_screen_follow_pitch = false;
            cfg.config_version = 3;
            cfg.save(game_dir);
        }
        if cfg.config_version < 4 {
            // v3 and earlier defaulted crosshair mode on for first-person
            // screens: opening the inventory grabbed the pointer, turned the
            // camera with the mouse and routed clicks through the centre ray
            // of a screen anchored from the camera matrix, which snapped the
            // view sideways and left inventory slots unclickable. Crosshair
            // mode is now off by default and never used for inventory /
            // creative screens in code; turn it off in saved configs too.
            cfg.use_crosshair_for_first_person = false;
            cfg.config_version = 4;
            cfg.save(game_dir);
        }
        cfg.clamp();
        cfg
    }

    pub fn save(&self, game_dir: &Path) {
        let path = Self::config_path(game_dir);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }
}

/// Default enabled screen IDs matching upstream `defaultEnabledScreens()`.
pub fn default_enabled_screens() -> Vec<String> {
    let ids = [
        "inventory",
        "creative",
        "container",
        "crafting",
        "furnace",
        "blast_furnace",
        "smoker",
        "anvil",
        "enchantment",
        "brewing_stand",
        "beacon",
        "hopper",
        "dispenser",
        "dropper",
        "shulker_box",
        "grindstone",
        "stonecutter",
        "loom",
        "cartography_table",
        "smithing_table",
        "merchant",
        "horse_inventory",
        "crafter",
    ];
    let set: BTreeSet<String> = ids.into_iter().map(str::to_owned).collect();
    set.into_iter().collect()
}
