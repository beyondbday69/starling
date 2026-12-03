//! `EaseGUIConfig.java`, `EaseGUIConfigFactory.java` and `ConfigManager.java`.
//!
//! The file is `config/easegui.json`, with the Java mod's schema (version 3), field
//! names and defaults, so a file written by either mod reads in the other.
//!
//! Not ported: `ConfigMigrator` (the schema 0 to 2 upgrades). A file older than
//! schema 3 is read as far as it parses and then filled in with the defaults.

use crate::category::WidgetCategory;
use crate::easing::EasingType;
use crate::profile::{AnimationProfile, CascadeDirection, PivotPoint};
use crate::screens::{self, ScreenType};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const CURRENT_SCHEMA_VERSION: u32 = 3;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EaseGuiConfig {
    pub schema_version: u32,
    pub global: GlobalSettings,
    pub screens: BTreeMap<String, ScreenSettings>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GlobalSettings {
    pub enabled: bool,
    pub background_animation_duration: u64,
    pub blur_all_transparent_screens: bool,
    pub background_dimming_intensity: f32,
    pub background_animation_easing: EasingType,
    pub element_profiles: BTreeMap<WidgetCategory, AnimationProfile>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenSettings {
    pub enabled: bool,
    pub custom_profiles: BTreeMap<WidgetCategory, AnimationProfile>,
    // Title screen
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<LogoSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub splash: Option<SplashSettings>,
    // Advancements screen
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_profile: Option<AnimationProfile>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tabs_profile: Option<AnimationProfile>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogoSettings {
    pub animate_whole_text: bool,
    pub logo_profile: Option<AnimationProfile>,
    pub edition_profile: Option<AnimationProfile>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SplashSettings {
    pub enabled: bool,
    pub splash_delay: u64,
    pub splash_duration: u64,
    pub splash_easing: Option<EasingType>,
}

impl Default for EaseGuiConfig {
    fn default() -> Self {
        let mut global = GlobalSettings::default();
        global
            .element_profiles
            .insert(WidgetCategory::ButtonLike, button_profile());
        global
            .element_profiles
            .insert(WidgetCategory::Text, text_profile());
        global
            .element_profiles
            .insert(WidgetCategory::Scrollable, scrollable_profile());
        global
            .element_profiles
            .insert(WidgetCategory::ListEntry, list_entry_profile());
        global
            .element_profiles
            .insert(WidgetCategory::Containers, container_profile());

        let mut screens_map = BTreeMap::new();
        for ty in screens::registered_types() {
            screens_map.insert(ty.id.to_string(), default_settings_for(ty));
        }
        screens_map.insert(
            screens::OTHER.id.to_string(),
            default_settings_for(&screens::OTHER),
        );

        EaseGuiConfig {
            schema_version: CURRENT_SCHEMA_VERSION,
            global,
            screens: screens_map,
        }
    }
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            background_animation_duration: 300,
            blur_all_transparent_screens: true,
            background_dimming_intensity: 0.20,
            background_animation_easing: EasingType::EaseOutCubic,
            element_profiles: BTreeMap::new(),
        }
    }
}

impl Default for ScreenSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            custom_profiles: BTreeMap::new(),
            logo: None,
            splash: None,
            window_profile: None,
            tabs_profile: None,
        }
    }
}

impl Default for SplashSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            splash_delay: 500,
            splash_duration: 500,
            splash_easing: None,
        }
    }
}

impl EaseGuiConfig {
    /// `ConfigManager.getProfileForCurrentContext`: the profile a category of element
    /// gets on a screen. `None` means no animation: the screen is switched off, the
    /// screen's own profile for the category is switched off, or the category has no
    /// profile (unknown and excluded elements).
    pub fn profile_for(
        &self,
        screen_id: &str,
        category: WidgetCategory,
    ) -> Option<&AnimationProfile> {
        if matches!(category, WidgetCategory::Unknown | WidgetCategory::Excluded) {
            return None;
        }
        if let Some(settings) = self.screens.get(screen_id) {
            if !settings.enabled {
                return None;
            }
            if let Some(custom) = settings.custom_profiles.get(&category) {
                return custom.enabled.then_some(custom);
            }
        }
        self.global.element_profiles.get(&category)
    }

    /// `ConfigManager.getProfile`: a screen's own profile (advancements window and
    /// tabs), `None` when animations or the screen are off.
    pub fn screen_profile<'a>(
        &'a self,
        screen_id: &str,
        pick: impl Fn(&'a ScreenSettings) -> Option<&'a AnimationProfile>,
    ) -> Option<&'a AnimationProfile> {
        if !self.global.enabled {
            return None;
        }
        let settings = self.screens.get(screen_id)?;
        if !settings.enabled {
            return None;
        }
        pick(settings)
    }

    /// `EaseGUIConfigFactory.mergeDefaults`: add what a file lacks. Returns whether it
    /// changed anything (and so should be saved). Never overwrites a value the file has.
    pub fn merge_defaults(&mut self) -> bool {
        let mut changed = false;
        if self.schema_version < CURRENT_SCHEMA_VERSION {
            self.schema_version = CURRENT_SCHEMA_VERSION;
            changed = true;
        }
        for ty in screens::registered_types()
            .iter()
            .chain(std::iter::once(&screens::OTHER))
        {
            match self.screens.get_mut(ty.id) {
                None => {
                    self.screens
                        .insert(ty.id.to_string(), default_settings_for(ty));
                    changed = true;
                }
                Some(settings) => changed |= populate_defaults(ty.id, settings),
            }
        }
        for category in WidgetCategory::GLOBAL {
            if let std::collections::btree_map::Entry::Vacant(slot) =
                self.global.element_profiles.entry(category)
            {
                slot.insert(default_profile_for(category));
                changed = true;
            }
        }
        changed
    }

    /// `ConfigManager.load`: read the file; a missing or unreadable one gives the
    /// defaults, and the defaults are written back so the player has a file to edit.
    pub fn load(path: &Path) -> EaseGuiConfig {
        let parsed = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<EaseGuiConfig>(&text).ok());
        match parsed {
            Some(mut config) => {
                if config.merge_defaults() {
                    let _ = config.save(path);
                }
                config
            }
            None => {
                let config = EaseGuiConfig::default();
                let _ = config.save(path);
                config
            }
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }
}

fn default_settings_for(ty: &ScreenType) -> ScreenSettings {
    let mut settings = ScreenSettings {
        enabled: ty.enabled_by_default,
        ..ScreenSettings::default()
    };
    populate_defaults(ty.id, &mut settings);
    settings
}

fn populate_defaults(screen_id: &str, settings: &mut ScreenSettings) -> bool {
    let mut changed = false;
    match screen_id {
        "title" => {
            if settings.logo.is_none() {
                settings.logo = Some(logo_settings());
                changed = true;
            }
            if settings.splash.is_none() {
                settings.splash = Some(splash_settings());
                changed = true;
            }
        }
        "advancements" => {
            if settings.window_profile.is_none() {
                settings.window_profile = Some(advancement_window_profile());
                changed = true;
            }
            if settings.tabs_profile.is_none() {
                settings.tabs_profile = Some(advancement_tabs_profile());
                changed = true;
            }
        }
        _ => {}
    }
    changed
}

pub fn default_profile_for(category: WidgetCategory) -> AnimationProfile {
    match category {
        WidgetCategory::ButtonLike => button_profile(),
        WidgetCategory::Text => text_profile(),
        WidgetCategory::Scrollable => scrollable_profile(),
        WidgetCategory::ListEntry => list_entry_profile(),
        WidgetCategory::Containers => container_profile(),
        WidgetCategory::Excluded | WidgetCategory::Unknown => AnimationProfile::default(),
    }
}

fn logo_settings() -> LogoSettings {
    LogoSettings {
        animate_whole_text: false,
        logo_profile: Some(
            AnimationProfile::new()
                .duration(400)
                .initial_offset_y(10.0)
                .initial_scale(0.8)
                .initial_alpha(0.0)
                .cascade_delay(60)
                .cascade_direction(CascadeDirection::LeftToRight)
                .easing(EasingType::EaseOutBack)
                .pivot(PivotPoint::Center),
        ),
        edition_profile: Some(
            AnimationProfile::new()
                .duration(400)
                .initial_offset_y(5.0)
                .initial_scale(0.9)
                .initial_alpha(0.0)
                .easing(EasingType::EaseOutQuad)
                .pivot(PivotPoint::Center),
        ),
    }
}

fn splash_settings() -> SplashSettings {
    SplashSettings {
        enabled: true,
        splash_delay: 500,
        splash_duration: 500,
        splash_easing: Some(EasingType::EaseOutBack),
    }
}

fn advancement_window_profile() -> AnimationProfile {
    AnimationProfile::new()
        .duration(250)
        .initial_alpha(0.0)
        .initial_scale(0.8)
        .easing(EasingType::EaseOutCubic)
}

fn advancement_tabs_profile() -> AnimationProfile {
    AnimationProfile::new()
        .duration(400)
        .initial_offset_x(-40.0)
        .initial_alpha(0.0)
        .cascade_delay(45)
        .cascade_direction(CascadeDirection::LeftToRight)
        .easing(EasingType::EaseOutBack)
}

fn button_profile() -> AnimationProfile {
    AnimationProfile::new()
        .duration(400)
        .initial_offset_y(15.0)
        .initial_alpha(0.0)
        .cascade_delay(45)
        .cascade_direction(CascadeDirection::BottomToTop)
        .easing(EasingType::EaseOutBack)
}

fn text_profile() -> AnimationProfile {
    AnimationProfile::new()
        .duration(300)
        .initial_alpha(0.0)
        .easing(EasingType::Linear)
}

fn scrollable_profile() -> AnimationProfile {
    AnimationProfile::new()
        .duration(300)
        .initial_alpha(0.0)
        .easing(EasingType::EaseOutBack)
}

fn list_entry_profile() -> AnimationProfile {
    AnimationProfile::new()
        .duration(350)
        .initial_offset_y(15.0)
        .initial_alpha(0.0)
        .cascade_delay(45)
        .easing(EasingType::EaseOutCubic)
}

fn container_profile() -> AnimationProfile {
    AnimationProfile::new()
        .duration(250)
        .initial_offset_y(20.0)
        .initial_alpha(0.0)
        .easing(EasingType::EaseOutCubic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_java_factory() {
        let c = EaseGuiConfig::default();
        assert_eq!(c.schema_version, 3);
        assert!(c.global.enabled);
        assert_eq!(c.global.background_animation_duration, 300);
        assert!((c.global.background_dimming_intensity - 0.20).abs() < 1e-6);
        assert_eq!(
            c.global.background_animation_easing,
            EasingType::EaseOutCubic
        );

        let b = &c.global.element_profiles[&WidgetCategory::ButtonLike];
        assert_eq!((b.duration, b.cascade_delay), (400, 45));
        assert_eq!(b.initial_offset.y, 15.0);
        assert_eq!(b.cascade_direction, CascadeDirection::BottomToTop);
        assert_eq!(b.easing, EasingType::EaseOutBack);

        let t = &c.global.element_profiles[&WidgetCategory::Text];
        assert_eq!((t.duration, t.easing), (300, EasingType::Linear));
        let l = &c.global.element_profiles[&WidgetCategory::ListEntry];
        assert_eq!((l.duration, l.cascade_delay), (350, 45));
        let k = &c.global.element_profiles[&WidgetCategory::Containers];
        assert_eq!((k.duration, k.initial_offset.y), (250, 20.0));
    }

    #[test]
    fn title_and_advancements_get_their_extra_settings() {
        let c = EaseGuiConfig::default();
        let title = &c.screens["title"];
        let logo = title.logo.as_ref().unwrap();
        assert!(!logo.animate_whole_text);
        let lp = logo.logo_profile.as_ref().unwrap();
        assert_eq!(
            (lp.cascade_delay, lp.cascade_direction),
            (60, CascadeDirection::LeftToRight)
        );
        let splash = title.splash.as_ref().unwrap();
        assert_eq!((splash.splash_delay, splash.splash_duration), (500, 500));
        assert_eq!(splash.splash_easing, Some(EasingType::EaseOutBack));

        let adv = &c.screens["advancements"];
        assert_eq!(adv.window_profile.as_ref().unwrap().duration, 250);
        assert_eq!(adv.tabs_profile.as_ref().unwrap().initial_offset.x, -40.0);
        assert!(c.screens["pause"].logo.is_none());
    }

    #[test]
    fn other_is_off_and_registered_screens_are_on() {
        let c = EaseGuiConfig::default();
        assert!(!c.screens["other"].enabled);
        assert!(c.screens["options"].enabled);
        assert!(c.screens.contains_key("other_containers"));
    }

    #[test]
    fn profile_lookup_follows_the_java_order() {
        let mut c = EaseGuiConfig::default();
        // Global profile when the screen has no custom one.
        assert_eq!(
            c.profile_for("options", WidgetCategory::ButtonLike)
                .unwrap()
                .duration,
            400
        );
        // A custom profile wins.
        c.screens
            .get_mut("options")
            .unwrap()
            .custom_profiles
            .insert(
                WidgetCategory::ButtonLike,
                AnimationProfile::new().duration(100),
            );
        assert_eq!(
            c.profile_for("options", WidgetCategory::ButtonLike)
                .unwrap()
                .duration,
            100
        );
        // A disabled custom profile means no animation, not "fall back to global".
        c.screens
            .get_mut("options")
            .unwrap()
            .custom_profiles
            .insert(
                WidgetCategory::ButtonLike,
                AnimationProfile::new().enabled(false),
            );
        assert!(c
            .profile_for("options", WidgetCategory::ButtonLike)
            .is_none());
        // A disabled screen has none at all.
        c.screens.get_mut("pause").unwrap().enabled = false;
        assert!(c.profile_for("pause", WidgetCategory::Text).is_none());
        // Unknown and excluded elements never animate.
        assert!(c.profile_for("options", WidgetCategory::Unknown).is_none());
        assert!(c.profile_for("options", WidgetCategory::Excluded).is_none());
        // A screen the config does not list uses the global profile.
        assert!(c
            .profile_for("never_heard_of_it", WidgetCategory::Text)
            .is_some());
    }

    #[test]
    fn json_round_trip_keeps_everything() {
        let c = EaseGuiConfig::default();
        let text = serde_json::to_string_pretty(&c).unwrap();
        let back: EaseGuiConfig = serde_json::from_str(&text).unwrap();
        assert_eq!(c, back);
    }

    #[test]
    fn json_looks_like_the_java_file() {
        let v = serde_json::to_value(EaseGuiConfig::default()).unwrap();
        assert_eq!(v["schema_version"], 3);
        assert_eq!(v["global"]["background_animation_easing"], "ease_out_cubic");
        assert_eq!(
            v["global"]["element_profiles"]["button_like"]["cascade_direction"],
            "bottom_to_top"
        );
        assert_eq!(
            v["screens"]["title"]["splash"]["splash_easing"],
            "ease_out_back"
        );
        assert!(v["screens"]["pause"].get("logo").is_none());
    }

    #[test]
    fn merge_fills_gaps_but_keeps_the_players_values() {
        let mut c: EaseGuiConfig = serde_json::from_str(
            r#"{"schema_version": 2,
                "global": {"enabled": false, "background_animation_duration": 123},
                "screens": {"title": {"enabled": false}}}"#,
        )
        .unwrap();
        assert!(c.merge_defaults());
        assert_eq!(c.schema_version, 3);
        assert!(!c.global.enabled);
        assert_eq!(c.global.background_animation_duration, 123);
        // The title screen kept `enabled: false` and gained its logo and splash.
        assert!(!c.screens["title"].enabled);
        assert!(c.screens["title"].logo.is_some() && c.screens["title"].splash.is_some());
        // Missing screens and global profiles came back.
        assert!(c.screens.contains_key("anvil"));
        assert_eq!(c.global.element_profiles.len(), 5);
        // Nothing left to add.
        assert!(!c.merge_defaults());
    }

    #[test]
    fn load_writes_defaults_for_a_missing_file_and_survives_a_broken_one() {
        let dir = std::env::temp_dir().join(format!("easegui-core-test-{}", std::process::id()));
        let path = dir.join("config").join("easegui.json");
        let _ = std::fs::remove_dir_all(&dir);

        let c = EaseGuiConfig::load(&path);
        assert_eq!(c, EaseGuiConfig::default());
        assert!(path.exists());

        std::fs::write(&path, "{ this is not json").unwrap();
        let c = EaseGuiConfig::load(&path);
        assert_eq!(c, EaseGuiConfig::default());
        // ...and the broken file was replaced by a readable one.
        let again: EaseGuiConfig =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(again, EaseGuiConfig::default());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
