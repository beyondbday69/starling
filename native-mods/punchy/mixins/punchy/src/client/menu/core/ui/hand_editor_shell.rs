//! Port of `punchy.client.menu.core.ui.HandEditorShell`: the hand
//! editor's shell — panel plus the live-hand feed slots.

use crate::client::menu::core::live_hand::LiveHand;
use crate::client::tuning::hand_editor_data::HandEditorData;

/// The editor shell's state.
#[derive(Clone, Debug, Default)]
pub struct HandEditorShell {
    pub data: HandEditorData,
    pub left_hand: LiveHand,
    pub right_hand: LiveHand,
}
