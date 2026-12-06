//! Port of `punchy.client.render.ArmLayers`: the layering of
//! the first-person arm — the arm itself, its sleeve/second
//! layer and the held item render in a fixed order, and a part's
//! layer decides which pose delta moves it (the arm and sleeve
//! take the arm delta; the item takes the grip delta).

/// A render layer of the hand pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArmLayer {
    Arm,
    Sleeve,
    Item,
    /// The map's two-handed grip: both arms take their own arm
    /// deltas and the map takes the main grip delta.
    Map,
}

impl ArmLayer {
    /// Whether this layer is moved by the grip (item) delta
    /// rather than the arm delta.
    pub fn uses_grip_delta(self) -> bool {
        matches!(self, ArmLayer::Item | ArmLayer::Map)
    }
}

/// The draw order of the layers (back to front).
pub const DRAW_ORDER: [ArmLayer; 4] = [
    ArmLayer::Arm,
    ArmLayer::Sleeve,
    ArmLayer::Item,
    ArmLayer::Map,
];
