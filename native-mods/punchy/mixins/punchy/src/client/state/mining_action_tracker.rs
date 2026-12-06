//! Port of `punchy.client.state.MiningActionTracker`: the one-shot
//! `mine_start` / `mine_stop` edges the mining machine consumes, fed
//! from the snapshot's mining event fields (Java's block-breaking mixin
//! events, as data).

use super::PlayerSnapshot;

/// One-shot mining start/stop tracking.
#[derive(Clone, Debug, Default)]
pub struct MiningActionTracker {
    started: bool,
    stopped: bool,
    active: bool,
}

impl MiningActionTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed(&mut self, snap: &PlayerSnapshot) {
        if snap.mine_started {
            self.started = true;
            self.active = true;
        }
        if snap.mine_stopped || !snap.mining {
            if self.active && snap.mine_stopped {
                self.stopped = true;
            }
            if !snap.mining {
                self.active = false;
            }
        }
    }

    pub fn started(&self) -> bool {
        self.started
    }

    pub fn stopped(&self) -> bool {
        self.stopped
    }

    pub fn active(&self) -> bool {
        self.active
    }

    /// Take (and clear) the start edge.
    pub fn consume_started(&mut self) -> bool {
        let was = self.started;
        self.started = false;
        was
    }

    /// Take (and clear) the stop edge.
    pub fn consume_stopped(&mut self) -> bool {
        let was = self.stopped;
        self.stopped = false;
        was
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
