//! Port of `punchy.client.api.KeyGuard`: a set of keys currently
//! held down, used to turn a stream of key events into presses
//! (an event for a key already down is a repeat, not a press).
//!
//! Java's `HashSet<Integer>` becomes a `HashSet<i32>`; the four
//! operations keep their exact semantics, including `press`
//! returning whether the key was newly added.

use std::collections::HashSet;

/// Java's `KeyGuard` (an instance class, unlike most of the API's
/// statics — callers own one per key consumer).
#[derive(Clone, Debug, Default)]
pub struct KeyGuard {
    down: HashSet<i32>,
}

impl KeyGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `hold`: mark a key down without reporting a press.
    pub fn hold(&mut self, key: i32) {
        self.down.insert(key);
    }

    /// Java's `press`: mark a key down; true only when it was not
    /// already down (a fresh press, not a repeat).
    pub fn press(&mut self, key: i32) -> bool {
        self.down.insert(key)
    }

    /// Java's `release`: mark a key up.
    pub fn release(&mut self, key: i32) {
        self.down.remove(&key);
    }

    /// Java's `held`: whether the key is currently down.
    pub fn held(&self, key: i32) -> bool {
        self.down.contains(&key)
    }
}
