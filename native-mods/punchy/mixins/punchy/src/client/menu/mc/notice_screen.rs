//! Port of `punchy.client.menu.mc.NoticeScreen`: the notice
//! screen's host state (the compatibility warnings as a screen).

use crate::client::gui::compatibility_warning_screen::Notice;

/// The notice screen's state.
#[derive(Clone, Debug, Default)]
pub struct NoticeScreen {
    pub notices: Vec<Notice>,
    pub dismissed: bool,
}
