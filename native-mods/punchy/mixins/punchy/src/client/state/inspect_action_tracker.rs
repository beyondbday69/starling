//! Port of `punchy.client.state.InspectActionTracker`: the one-shot
//! inspect-key record the inspect machine consumes, fed from the
//! snapshot's inspect event field (Java's keybind poll, as data).

use super::PlayerSnapshot;

/// One-shot inspect tracking.
#[derive(Clone, Debug, Default)]
pub struct InspectActionTracker {
    triggered: bool,
}

impl InspectActionTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed(&mut self, snap: &PlayerSnapshot) {
        if snap.inspect_event {
            self.triggered = true;
        }
    }

    pub fn triggered(&self) -> bool {
        self.triggered
    }

    pub fn consume(&mut self) -> bool {
        let was = self.triggered;
        self.triggered = false;
        was
    }

    pub fn clear(&mut self) {
        self.triggered = false;
    }
}
