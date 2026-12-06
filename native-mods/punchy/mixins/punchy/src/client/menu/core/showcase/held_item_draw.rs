//! Port of `punchy.client.menu.core.showcase.HeldItemDraw`: how
//! the held item is drawn in the preview — its placement plus the
//! arm rig it binds to.

use super::item_placement::ItemPlacement;

/// A held-item draw request.
#[derive(Clone, Debug, PartialEq)]
pub struct HeldItemDraw {
    pub item_id: String,
    pub placement: ItemPlacement,
    pub left: bool,
}
