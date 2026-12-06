//! Port of `punchy.client.menu.mc.HandFrame`: one frame of hand
//! data for the editor's live feed.

use crate::client::menu::core::live_hand::LiveHand;

/// A frame's two hands.
#[derive(Clone, Debug, Default)]
pub struct HandFrame {
    pub left: LiveHand,
    pub right: LiveHand,
}
