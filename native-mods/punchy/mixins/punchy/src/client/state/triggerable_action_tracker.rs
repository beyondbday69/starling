//! Port of `punchy.client.state.TriggerableActionTracker`: the
//! one-shot record of triggerable-key presses (each carrying the
//! key's clip/type name) the triggerable machine consumes, fed from
//! the snapshot's triggerable event field.

use super::PlayerSnapshot;

/// One-shot triggerable-key tracking.
#[derive(Clone, Debug, Default)]
pub struct TriggerableActionTracker {
    pending: Option<String>,
}

impl TriggerableActionTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed(&mut self, snap: &PlayerSnapshot) {
        if let Some(name) = &snap.triggerable_event {
            self.pending = Some(name.clone());
        }
    }

    pub fn pending(&self) -> Option<&str> {
        self.pending.as_deref()
    }

    /// Take the pending trigger name, if any.
    pub fn consume(&mut self) -> Option<String> {
        self.pending.take()
    }

    pub fn clear(&mut self) {
        self.pending = None;
    }
}
