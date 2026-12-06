//! Port of `punchy.client.render.MapPose`: the map's pose in
//! hand — a held map takes both hands (or one, when the other
//! holds something), and Punchy's clips address the map through
//! the main hand's grip chain with the off arm posed onto the
//! map's far edge. The decision of which grip chain drives the
//! map is this file's whole content.

use crate::client::state::Hand;

/// How a held map is gripped this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapGrip {
    /// Both hands on the map (the other hand is empty).
    TwoHanded,
    /// Only the holding hand; the other hand is busy.
    OneHanded,
}

pub fn map_grip(holding_hand: Hand, other_hand_empty: bool) -> MapGrip {
    if other_hand_empty {
        MapGrip::TwoHanded
    } else {
        let _ = holding_hand;
        MapGrip::OneHanded
    }
}

/// Whether the off hand's arm is posed onto the map (two-handed
/// grip only).
pub fn off_hand_on_map(grip: MapGrip) -> bool {
    grip == MapGrip::TwoHanded
}
