//! Port of `punchy.client.state.OffhandVisualState`: what the offhand
//! is *visually* doing, which can differ from its logical state while
//! a two-handed clip drives both arms (the shield's kept visual hold,
//! the offhand item a dual-handed clip shows, …). The render side
//! (Stage 3) reads this; the machines write it.

use super::{Arm, ItemSnapshot, PlayerSnapshot};

/// The offhand's visual state for this tick.
#[derive(Clone, Debug, Default)]
pub struct OffhandVisualState {
    /// The stack the offhand visually holds (may be an override).
    pub visual_stack: ItemSnapshot,
    /// The offhand item is visually hidden this tick.
    pub hidden: bool,
    /// A dual-handed window is driving the offhand arm.
    pub dual_handed_driven: bool,
    /// The offhand shield's visual hold is being kept (use key still
    /// down after the logical use ended).
    pub shield_hold_kept: bool,
}

impl OffhandVisualState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Refresh the plain (non-override) fields from the snapshot.
    pub fn tick(&mut self, snap: &PlayerSnapshot) {
        self.visual_stack = snap.off_hand.clone();
        self.shield_hold_kept = snap.use_held
            && snap.off_hand.is_shield()
            && !(snap.using_item && snap.used_hand == super::Hand::Off);
    }

    pub fn set_dual_handed_driven(&mut self, driven: bool) {
        self.dual_handed_driven = driven;
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
    }

    /// The arm the visual state describes (always the offhand arm).
    pub fn arm(&self, snap: &PlayerSnapshot) -> Arm {
        super::Hand::Off.arm(snap.main_arm)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
