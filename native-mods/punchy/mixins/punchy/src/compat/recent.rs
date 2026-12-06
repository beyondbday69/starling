//! Port of `punchy.compat.Recent`: a memoising predicate — the
//! wrapped condition is re-evaluated for a player at most once
//! per 10 ms window; calls inside the window (for the same
//! player) return the cached answer.
//!
//! Java keys the cache on the player object (held weakly) and
//! reads `System.nanoTime` itself. Here the player is an opaque
//! token the caller picks (an entity id is the natural choice)
//! and the caller supplies the time, so the helper stays
//! host-independent and testable.

/// Java's `Recent.FOR_NANOS`: the memo window, in nanoseconds.
pub const FOR_NANOS: i64 = 10_000_000;

/// The memoising predicate (Java's `Recent`).
pub struct Recent<F: FnMut(u64) -> bool> {
    condition: F,
    player: Option<u64>,
    until: i64,
    answer: bool,
}

impl<F: FnMut(u64) -> bool> Recent<F> {
    pub fn new(condition: F) -> Self {
        Self {
            condition,
            player: None,
            until: 0,
            answer: false,
        }
    }

    /// Java's `Recent.test`: `who` is the player token,
    /// `now_nanos` the caller's monotonic clock in nanoseconds.
    pub fn test(&mut self, who: u64, now_nanos: i64) -> bool {
        if self.player != Some(who) || now_nanos - self.until >= 0 {
            self.answer = (self.condition)(who);
            self.player = Some(who);
            self.until = now_nanos + FOR_NANOS;
        }
        self.answer
    }
}
