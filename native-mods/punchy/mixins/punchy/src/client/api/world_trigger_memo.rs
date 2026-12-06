//! Port of `punchy.client.api.WorldTriggerMemo`: a one-second
//! memo of world-trigger answers, keyed by trigger identity.
//!
//! Divergence: Java keys the memo by the trigger object's
//! identity and holds the level in a `WeakReference`; the port
//! keys by an opaque `u64` trigger token the caller assigns per
//! trigger object and stores the level as an opaque `u64` token
//! compared by value — the same semantics for the memo's one
//! caller pattern (same trigger, same level, same position,
//! within the kept second).

use std::cell::RefCell;
use std::collections::HashMap;

use super::values::now_nanos;

/// Java's `KEPT_NANOS`: an answer is kept for one second.
pub const KEPT_NANOS: i64 = 1_000_000_000;

#[derive(Clone, Copy, Debug, Default)]
struct Answer {
    level: u64,
    position: i64,
    until: i64,
    matches: bool,
}

thread_local! {
    static ANSWERS: RefCell<HashMap<u64, Answer>> = RefCell::new(HashMap::new());
}

/// Java's `known`: a fresh answer exists for this trigger, level
/// and position.
pub fn known(trigger: u64, level: u64, position: i64) -> bool {
    ANSWERS.with(|answers| {
        let answers = answers.borrow();
        match answers.get(&trigger) {
            Some(answer) => {
                answer.position == position
                    && answer.until - now_nanos() > 0
                    && answer.level == level
            }
            None => false,
        }
    })
}

/// Java's `answer`: the memoized match flag for the trigger
/// (false when nothing is memoized).
pub fn answer(trigger: u64) -> bool {
    ANSWERS.with(|answers| {
        answers
            .borrow()
            .get(&trigger)
            .map(|answer| answer.matches)
            .unwrap_or(false)
    })
}

/// Java's `keep`: memoize `matches` for the trigger at this level
/// and position, for one second.
pub fn keep(trigger: u64, level: u64, position: i64, matches: bool) {
    ANSWERS.with(|answers| {
        let mut answers = answers.borrow_mut();
        let answer = answers.entry(trigger).or_default();
        answer.level = level;
        answer.position = position;
        answer.until = now_nanos() + KEPT_NANOS;
        answer.matches = matches;
    })
}

/// Java's `forget`: drop every memoized answer.
pub fn forget() {
    ANSWERS.with(|answers| answers.borrow_mut().clear());
}
