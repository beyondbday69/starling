//! Port of `punchy.client.menu.mc.HandEditorScreen`: the hand
//! editor screen's host state (the shell plus its last frame).

use super::hand_frame::HandFrame;
use crate::client::menu::core::ui::hand_editor_shell::HandEditorShell;

/// The hand editor screen's state.
#[derive(Clone, Debug, Default)]
pub struct HandEditorScreen {
    pub shell: HandEditorShell,
    pub frame: HandFrame,
}
