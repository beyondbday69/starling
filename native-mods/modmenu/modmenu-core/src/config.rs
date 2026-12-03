//! `ModMenuConfig.java`: the options, their defaults and `config/modmenu.json`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

use crate::info::ModInfo;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sorting {
    #[default]
    Ascending,
    Descending,
    HasUpdate,
}

impl Sorting {
    pub const ALL: [Sorting; 3] = [Sorting::Ascending, Sorting::Descending, Sorting::HasUpdate];

    pub fn key(self) -> &'static str {
        match self {
            Sorting::Ascending => "option.modmenu.sorting.ascending",
            Sorting::Descending => "option.modmenu.sorting.descending",
            Sorting::HasUpdate => "option.modmenu.sorting.has_update",
        }
    }

    pub fn fallback(self) -> &'static str {
        match self {
            Sorting::Ascending => "A-Z",
            Sorting::Descending => "Z-A",
            Sorting::HasUpdate => "Has Update",
        }
    }

    /// The next value (or the one before, going back), wrapping round.
    pub fn cycle(self, step: i32) -> Sorting {
        cycle(&Self::ALL, self, step)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibraryVisibility {
    False,
    #[default]
    WithConfig,
    True,
}

impl LibraryVisibility {
    pub const ALL: [LibraryVisibility; 3] = [
        LibraryVisibility::False,
        LibraryVisibility::WithConfig,
        LibraryVisibility::True,
    ];

    pub fn key(self) -> &'static str {
        match self {
            LibraryVisibility::False => "option.modmenu.show_libraries.false",
            LibraryVisibility::WithConfig => "option.modmenu.show_libraries.with_config",
            LibraryVisibility::True => "option.modmenu.show_libraries.true",
        }
    }

    pub fn fallback(self) -> &'static str {
        match self {
            LibraryVisibility::False => "Libraries: Hidden",
            LibraryVisibility::WithConfig => "Libraries: With Config",
            LibraryVisibility::True => "Libraries: Shown",
        }
    }

    /// `LibraryVisibility.hideMod`.
    pub fn hide_mod(self, mod_is_library: bool, has_config: bool) -> bool {
        match self {
            LibraryVisibility::True => false,
            LibraryVisibility::False => mod_is_library,
            LibraryVisibility::WithConfig => mod_is_library && !has_config,
        }
    }

    pub fn cycle(self, step: i32) -> LibraryVisibility {
        cycle(&Self::ALL, self, step)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModCountLocation {
    #[default]
    TitleScreen,
    ModsButton,
    TitleScreenAndModsButton,
    None,
}

impl ModCountLocation {
    pub fn on_title_screen(self) -> bool {
        matches!(self, Self::TitleScreen | Self::TitleScreenAndModsButton)
    }

    pub fn on_mods_button(self) -> bool {
        matches!(self, Self::ModsButton | Self::TitleScreenAndModsButton)
    }
}

/// `TitleMenuButtonStyle`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TitleButtonStyle {
    Classic,
    ReplaceRealms,
    Shrink,
    #[default]
    Icon,
}

impl TitleButtonStyle {
    pub fn short_text(self) -> bool {
        matches!(self, Self::Shrink | Self::Icon)
    }
}

/// `GameMenuButtonStyle` (`replace` and `below_bugs` are old names for these two).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameMenuButtonStyle {
    #[serde(alias = "below_bugs")]
    Insert,
    #[default]
    #[serde(alias = "replace", alias = "replace_bugs")]
    Icon,
}

fn cycle<T: Copy + PartialEq>(all: &[T], now: T, step: i32) -> T {
    let n = all.len() as i32;
    let i = all.iter().position(|v| *v == now).unwrap_or(0) as i32;
    all[((i + step) % n + n) as usize % all.len()]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ModMenuConfig {
    pub sorting: Sorting,
    pub count_libraries: bool,
    pub compact_list: bool,
    pub count_children: bool,
    pub mods_button_style: TitleButtonStyle,
    pub game_menu_button_style: GameMenuButtonStyle,
    pub count_hidden_mods: bool,
    pub mod_count_location: ModCountLocation,
    pub hide_mod_links: bool,
    pub show_libraries: LibraryVisibility,
    pub hide_badges: bool,
    pub translate_names: bool,
    pub translate_descriptions: bool,
    pub quick_configure: bool,
    // File-only options.
    pub modify_title_screen: bool,
    pub modify_game_menu: bool,
    pub hide_config_buttons: bool,
    pub config_mode: bool,
    pub hidden_mods: BTreeSet<String>,
    pub hidden_configs: BTreeSet<String>,
}

impl Default for ModMenuConfig {
    fn default() -> Self {
        ModMenuConfig {
            sorting: Sorting::Ascending,
            count_libraries: true,
            compact_list: false,
            count_children: true,
            mods_button_style: TitleButtonStyle::Icon,
            game_menu_button_style: GameMenuButtonStyle::Icon,
            count_hidden_mods: true,
            mod_count_location: ModCountLocation::TitleScreen,
            hide_mod_links: false,
            show_libraries: LibraryVisibility::WithConfig,
            hide_badges: false,
            translate_names: true,
            translate_descriptions: true,
            quick_configure: true,
            modify_title_screen: true,
            modify_game_menu: true,
            hide_config_buttons: false,
            config_mode: false,
            hidden_mods: BTreeSet::new(),
            hidden_configs: BTreeSet::new(),
        }
    }
}

impl ModMenuConfig {
    /// A missing or unreadable file gives the defaults, as the Java mod's does.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }

    /// Whether `ModMenu.isHidden` / the library setting leaves `m` out of the list.
    pub fn hides(&self, m: &ModInfo) -> bool {
        m.hidden
            || self.hidden_mods.contains(&m.id)
            || self.show_libraries.hide_mod(m.is_library(), m.has_config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::info::{Badge, Source};

    #[test]
    fn defaults_are_the_java_ones() {
        let c = ModMenuConfig::default();
        assert_eq!(c.sorting, Sorting::Ascending);
        assert_eq!(c.show_libraries, LibraryVisibility::WithConfig);
        assert_eq!(c.mods_button_style, TitleButtonStyle::Icon);
        assert_eq!(c.mod_count_location, ModCountLocation::TitleScreen);
        assert!(c.count_libraries && c.count_children && c.count_hidden_mods);
        assert!(!c.compact_list && !c.hide_badges && !c.config_mode);
    }

    #[test]
    fn cycling_wraps_both_ways() {
        assert_eq!(Sorting::Ascending.cycle(1), Sorting::Descending);
        assert_eq!(Sorting::HasUpdate.cycle(1), Sorting::Ascending);
        assert_eq!(Sorting::Ascending.cycle(-1), Sorting::HasUpdate);
        assert_eq!(LibraryVisibility::True.cycle(1), LibraryVisibility::False);
    }

    #[test]
    fn library_visibility_matches_hide_mod() {
        use LibraryVisibility::*;
        // (visibility, is library, has config) -> hidden
        for (v, lib, cfg, hidden) in [
            (True, true, false, false),
            (False, true, true, true),
            (False, false, false, false),
            (WithConfig, true, false, true),
            (WithConfig, true, true, false),
            (WithConfig, false, false, false),
        ] {
            assert_eq!(v.hide_mod(lib, cfg), hidden, "{v:?} lib={lib} cfg={cfg}");
        }
    }

    #[test]
    fn a_partial_file_keeps_the_other_defaults() {
        let c: ModMenuConfig =
            serde_json::from_str(r#"{"sorting":"descending","game_menu_button_style":"replace"}"#)
                .unwrap();
        assert_eq!(c.sorting, Sorting::Descending);
        assert_eq!(c.game_menu_button_style, GameMenuButtonStyle::Icon);
        assert!(c.count_libraries);
    }

    #[test]
    fn saves_and_loads_round_trip() {
        let dir = std::env::temp_dir().join(format!("modmenu-test-{}", std::process::id()));
        let path = dir.join("modmenu.json");
        let mut c = ModMenuConfig {
            compact_list: true,
            ..Default::default()
        };
        c.hidden_mods.insert("secret".into());
        c.save(&path).unwrap();
        assert_eq!(ModMenuConfig::load(&path), c);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(ModMenuConfig::load(&path), ModMenuConfig::default());
    }

    #[test]
    fn hidden_mods_and_libraries_are_left_out() {
        let mut c = ModMenuConfig::default();
        let mut lib = ModInfo::new("api", "API", "1", Source::Native);
        lib.badges.insert(Badge::Library);
        assert!(c.hides(&lib));
        lib.has_config = true;
        assert!(!c.hides(&lib));
        c.hidden_mods.insert("api".into());
        assert!(c.hides(&lib));
    }
}
