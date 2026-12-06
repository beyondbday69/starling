//! Port of `punchy.client.state.AttackActionTracker`: the one-shot
//! record of attack input the attack machine consumes. In Java the
//! tracker is fed by input mixins; here it is fed from the snapshot's
//! attack/swing event fields, which are those same mixin events as data.

use super::{Hand, PlayerSnapshot};

/// One-shot attack tracking: `triggered` is set by an attack event and
/// cleared by `consume`.
#[derive(Clone, Debug, Default)]
pub struct AttackActionTracker {
    triggered: bool,
    last_hand: Option<Hand>,
    last_critical: bool,
    pending_critical: bool,
}

impl AttackActionTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one tick of snapshot events (Java's mixin entry points:
    /// attack key pressed / hand swung).
    pub fn feed(&mut self, snap: &PlayerSnapshot) {
        if snap.attack_event {
            self.triggered = true;
            self.last_hand = Some(Hand::Main);
            if snap.swing_critical {
                self.pending_critical = true;
            }
        }
        if let Some(hand) = snap.swing_event {
            self.triggered = true;
            self.last_hand = Some(hand);
            self.last_critical = snap.swing_critical || self.pending_critical;
            self.pending_critical = false;
        }
    }

    pub fn triggered(&self) -> bool {
        self.triggered
    }

    pub fn last_hand(&self) -> Option<Hand> {
        self.last_hand
    }

    pub fn last_critical(&self) -> bool {
        self.last_critical
    }

    /// Take the pending attack, clearing the one-shot flags (Java's
    /// `consume`).
    pub fn consume(&mut self) -> bool {
        let was = self.triggered;
        self.triggered = false;
        was
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
