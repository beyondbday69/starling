//! Port of `punchy.client.menu.core.LiveHand`: the live hand feed
//! for the menu's hand editor — the current hand pose summary the
//! editor displays. The data is supplied by the host each frame;
//! the model here is the summary shape.

/// A live hand summary.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveHand {
    /// The clip currently playing on this hand, if any.
    pub clip: Option<String>,
    /// The hand's item id.
    pub item_id: String,
    /// Whether the hand is the main hand.
    pub main: bool,
}
