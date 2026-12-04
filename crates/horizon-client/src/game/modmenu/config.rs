//! Mod Menu configuration, ported from `com.terraformersmc.modmenu.config.ModMenuConfig`.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::model::{ModInfo, UpdateChannel};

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

    pub fn value_key(self) -> &'static str {
        match self {
            Sorting::Ascending => "option.modmenu.sorting.ascending",
            Sorting::Descending => "option.modmenu.sorting.descending",
            Sorting::HasUpdate => "option.modmenu.sorting.has_update",
        }
    }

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

    pub fn value_key(self) -> &'static str {
        match self {
            LibraryVisibility::False => "option.modmenu.show_libraries.false",
            LibraryVisibility::WithConfig => "option.modmenu.show_libraries.with_config",
            LibraryVisibility::True => "option.modmenu.show_libraries.true",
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
    pub const ALL: [ModCountLocation; 4] = [
        ModCountLocation::TitleScreen,
        ModCountLocation::ModsButton,
        ModCountLocation::TitleScreenAndModsButton,
        ModCountLocation::None,
    ];

    pub fn value_key(self) -> &'static str {
        match self {
            Self::TitleScreen => "option.modmenu.mod_count_location.title_screen",
            Self::ModsButton => "option.modmenu.mod_count_location.mods_button",
            Self::TitleScreenAndModsButton => {
                "option.modmenu.mod_count_location.title_screen_and_mods_button"
            }
            Self::None => "option.modmenu.mod_count_location.none",
        }
    }

    pub fn on_title_screen(self) -> bool {
        matches!(self, Self::TitleScreen | Self::TitleScreenAndModsButton)
    }

    pub fn on_mods_button(self) -> bool {
        matches!(self, Self::ModsButton | Self::TitleScreenAndModsButton)
    }

    pub fn cycle(self, step: i32) -> Self {
        cycle(&Self::ALL, self, step)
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
    pub const ALL: [TitleButtonStyle; 4] = [
        TitleButtonStyle::Classic,
        TitleButtonStyle::ReplaceRealms,
        TitleButtonStyle::Shrink,
        TitleButtonStyle::Icon,
    ];

    pub fn value_key(self) -> &'static str {
        match self {
            Self::Classic => "option.modmenu.mods_button_style.classic",
            Self::ReplaceRealms => "option.modmenu.mods_button_style.replace_realms",
            Self::Shrink => "option.modmenu.mods_button_style.shrink",
            Self::Icon => "option.modmenu.mods_button_style.icon",
        }
    }

    pub fn short_text(self) -> bool {
        matches!(self, Self::Shrink | Self::Icon)
    }

    pub fn cycle(self, step: i32) -> Self {
        cycle(&Self::ALL, self, step)
    }
}

/// `GameMenuButtonStyle` (`replace` and `below_bugs` are legacy aliases).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameMenuButtonStyle {
    #[serde(alias = "below_bugs")]
    Insert,
    #[default]
    #[serde(alias = "replace", alias = "replace_bugs")]
    Icon,
}

impl GameMenuButtonStyle {
    pub const ALL: [GameMenuButtonStyle; 2] =
        [GameMenuButtonStyle::Insert, GameMenuButtonStyle::Icon];

    pub fn value_key(self) -> &'static str {
        match self {
            Self::Insert => "option.modmenu.game_menu_button_style.insert",
            Self::Icon => "option.modmenu.game_menu_button_style.icon",
        }
    }

    pub fn short_text(self) -> bool {
        matches!(self, Self::Icon)
    }

    pub fn cycle(self, step: i32) -> Self {
        cycle(&Self::ALL, self, step)
    }
}

pub(crate) fn cycle<T: Copy + PartialEq>(all: &[T], now: T, step: i32) -> T {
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
    pub hide_mod_license: bool,
    pub hide_badges: bool,
    pub hide_mod_credits: bool,
    pub easter_eggs: bool,
    pub random_java_colors: bool,
    pub translate_names: bool,
    pub translate_descriptions: bool,
    pub update_checker: bool,
    pub button_update_badge: bool,
    pub update_channel: UpdateChannel,
    pub quick_configure: bool,
    // File-only options.
    pub modify_title_screen: bool,
    pub modify_game_menu: bool,
    pub hide_config_buttons: bool,
    pub config_mode: bool,
    pub disable_drag_and_drop: bool,
    pub hidden_mods: BTreeSet<String>,
    pub hidden_configs: BTreeSet<String>,
    pub disable_update_checker: BTreeSet<String>,
}

impl Default for ModMenuConfig {
    fn default() -> Self {
        Self {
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
            hide_mod_license: false,
            hide_badges: false,
            hide_mod_credits: false,
            easter_eggs: true,
            random_java_colors: false,
            translate_names: true,
            translate_descriptions: true,
            update_checker: true,
            button_update_badge: true,
            update_channel: UpdateChannel::Release,
            quick_configure: true,
            modify_title_screen: true,
            modify_game_menu: true,
            hide_config_buttons: false,
            config_mode: false,
            disable_drag_and_drop: false,
            hidden_mods: BTreeSet::new(),
            hidden_configs: BTreeSet::new(),
            disable_update_checker: BTreeSet::new(),
        }
    }
}

impl ModMenuConfig {
    pub fn file_path(game_dir: &Path) -> PathBuf {
        game_dir.join("config").join("modmenu.json")
    }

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

    /// Whether `ModMenu.isHidden` / `show_libraries` hides `m` from the list.
    pub fn hides(&self, m: &ModInfo) -> bool {
        m.hidden
            || self.hidden_mods.contains(&m.id)
            || self.show_libraries.hide_mod(m.is_library(), m.has_config)
    }
}

thread_local! {
    static CONFIG_CACHE: RefCell<Option<ModMenuConfig>> = const { RefCell::new(None) };
}

pub fn current(game_dir: &Path) -> ModMenuConfig {
    CONFIG_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .get_or_insert_with(|| ModMenuConfig::load(&ModMenuConfig::file_path(game_dir)))
            .clone()
    })
}

pub fn save_and_update(game_dir: &Path, config: ModMenuConfig) {
    let _ = config.save(&ModMenuConfig::file_path(game_dir));
    CONFIG_CACHE.with(|cache| {
        *cache.borrow_mut() = Some(config);
    });
}
