//! Port of `punchy.client.state.UseActionTracker`: the one-shot record
//! of use-item starts the use machine consumes, fed from the snapshot's
//! using-item edge (Java reads `isUsingItem` transitions in its mixin).

use super::{Hand, PlayerSnapshot};

/// One-shot use tracking.
#[derive(Clone, Debug, Default)]
pub struct UseActionTracker {
    triggered: bool,
    last_hand: Option<Hand>,
    was_using: bool,
}

impl UseActionTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed(&mut self, snap: &PlayerSnapshot) {
        if snap.using_item && !self.was_using {
            self.triggered = true;
            self.last_hand = Some(snap.used_hand);
        }
        self.was_using = snap.using_item;
    }

    pub fn triggered(&self) -> bool {
        self.triggered
    }

    pub fn last_hand(&self) -> Option<Hand> {
        self.last_hand
    }

    pub fn consume(&mut self) -> bool {
        let was = self.triggered;
        self.triggered = false;
        was
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
