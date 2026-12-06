//! Port of `punchy.client.state.InterfaceDelayState`: the short delay
//! after a GUI screen closes (or opens) during which interface-driven
//! animations (equip, idle) stay suppressed, so a hand doesn't swing
//! its hand-in/out just because a menu closed. Java counts in ticks
//! from the screen events; the snapshot carries the screen-open flag
//! and the container-closed event.

use super::PlayerSnapshot;

/// Ticks of suppression after a container closes (Java's delay).
pub const CLOSE_DELAY_TICKS: i32 = 6;

/// The interface-delay countdown.
#[derive(Clone, Debug, Default)]
pub struct InterfaceDelayState {
    ticks_remaining: i32,
    was_screen_open: bool,
}

impl InterfaceDelayState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tick(&mut self, snap: &PlayerSnapshot) {
        if snap.container_closed_event || (self.was_screen_open && !snap.screen_open) {
            self.ticks_remaining = CLOSE_DELAY_TICKS;
        } else if self.ticks_remaining > 0 {
            self.ticks_remaining -= 1;
        }
        self.was_screen_open = snap.screen_open;
    }

    /// True while interface animations should stay suppressed.
    pub fn is_delayed(&self) -> bool {
        self.ticks_remaining > 0
    }

    pub fn ticks_remaining(&self) -> i32 {
        self.ticks_remaining
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
