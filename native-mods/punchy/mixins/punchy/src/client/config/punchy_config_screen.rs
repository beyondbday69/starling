//! Port of `punchy.client.config.PunchyConfigScreen`: the config
//! screen's model — it is the full menu (see `client::menu`) opened at
//! the General page. Java's class is the Fabric screen subclass; the
//! port keeps the screen's *state* here and draws through the host's
//! settings/HUD facilities (see STAGE5_NOTES.md).

use crate::client::menu::MenuState;

/// The config screen's state: a menu state, opened on the General tab.
#[derive(Clone, Debug, Default)]
pub struct PunchyConfigScreen {
    pub menu: MenuState,
}

impl PunchyConfigScreen {
    pub fn new() -> Self {
        Self {
            menu: MenuState::open(),
        }
    }

    /// Java's screen title key.
    pub fn title_key(&self) -> &'static str {
        "punchy.menu.title"
    }
}
