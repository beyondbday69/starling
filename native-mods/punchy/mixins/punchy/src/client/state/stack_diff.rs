//! Port of `punchy.client.state.StackDiff`: per-hand held-stack change
//! detection for the equip machine. Java compares the live stacks each
//! tick; here it compares consecutive snapshots' item records (id +
//! count + the component flags the equip logic branches on).

use super::{Hand, ItemSnapshot, PlayerSnapshot};

/// The last seen stack per hand, and what changed since.
#[derive(Clone, Debug, Default)]
pub struct StackDiff {
    last_main: ItemSnapshot,
    last_off: ItemSnapshot,
    initialized: bool,
}

/// What changed for one hand in one tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HandChange {
    pub changed: bool,
    /// The hand went from empty to holding something.
    pub became_held: bool,
    /// The hand went from holding something to empty.
    pub became_empty: bool,
}

impl StackDiff {
    pub fn new() -> Self {
        Self::default()
    }

    /// Compare the snapshot's stacks with the last seen ones, remember
    /// the new ones, and report both hands' changes. The first update
    /// after construction only initializes (Java seeds its statics on
    /// the first tick the same way).
    pub fn update(&mut self, snap: &PlayerSnapshot) -> [HandChange; 2] {
        if !self.initialized {
            self.last_main = snap.main_hand.clone();
            self.last_off = snap.off_hand.clone();
            self.initialized = true;
            return [HandChange::default(); 2];
        }
        let main = diff_one(&self.last_main, &snap.main_hand);
        let off = diff_one(&self.last_off, &snap.off_hand);
        self.last_main = snap.main_hand.clone();
        self.last_off = snap.off_hand.clone();
        [main, off]
    }

    pub fn last(&self, hand: Hand) -> &ItemSnapshot {
        match hand {
            Hand::Main => &self.last_main,
            Hand::Off => &self.last_off,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

fn diff_one(old: &ItemSnapshot, new: &ItemSnapshot) -> HandChange {
    let changed = old.id != new.id || old.count != new.count;
    HandChange {
        changed,
        became_held: old.is_empty() && !new.is_empty(),
        became_empty: !old.is_empty() && new.is_empty(),
    }
}
