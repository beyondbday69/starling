//! Port of `punchy.client.replay.SwingWatch`: swing-start detection
//! for the viewed player — a swing starts when the swinging flag
//! rises, or when the swing time wraps while still swinging. The
//! first observation never counts (there is no previous state to
//! edge against).

use crate::client::state::Hand;

#[derive(Clone, Debug, Default)]
pub struct SwingWatch {
    was_swinging: bool,
    last_swing_time: i32,
    first: bool,
}

impl SwingWatch {
    pub fn new() -> Self {
        Self {
            first: true,
            ..Self::default()
        }
    }

    /// Java's `started(player)`: feed one tick of the viewed player's
    /// swing state (`swinging`, `swingTime`); true on a swing start.
    pub fn started(&mut self, swinging: bool, swing_time: i32) -> bool {
        let started =
            !self.first && swinging && (!self.was_swinging || swing_time < self.last_swing_time);
        self.first = false;
        self.was_swinging = swinging;
        self.last_swing_time = swing_time;
        started
    }

    /// Java's `hand(player)`: the swinging hand, defaulting to main
    /// when the entity reports none.
    pub fn hand(swinging_hand: Option<Hand>) -> Hand {
        swinging_hand.unwrap_or(Hand::Main)
    }
}
