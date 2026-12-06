//! Port of `punchy.client.menu.punchy.MenuPrefs`: the menu's own
//! preferences (the shell prefs, persisted with the menu — Java
//! keeps them apart from the main config).

pub use crate::client::menu::core::ui::shell_prefs::ShellPrefs as MenuPrefs;

/// The store key the glue persists the prefs under.
pub const STORE_KEY: &str = "menu_prefs.json";
