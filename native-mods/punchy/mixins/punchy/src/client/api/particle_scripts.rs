//! Port of `punchy.client.api.ParticleScripts`: the per-arm
//! queues of particle script bursts other code (clip events, API
//! calls) drops in, which the particle drawing merges into the
//! arm's own scripts at draw time.
//!
//! Java's queues are concurrent statics with `System.nanoTime`
//! stamps; this port keeps them in thread-locals (all Punchy
//! dispatch is on the game thread) with `Instant` stamps. One
//! deliberate shape difference: Java's `withBursts` returns its
//! shared static `MERGED` list (or the caller's own list); here
//! [`with_bursts`] returns an owned `Vec` — the merge result is
//! identical, the aliasing is not.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Java's `STALE_NANOS`: bursts older than a second are dropped.
pub const STALE: Duration = Duration::from_secs(1);
/// Java's `MAX_QUEUED`: per-arm queue cap.
pub const MAX_QUEUED: usize = 32;
/// Java's `MAX_PER_DRAW`: bursts merged per draw.
pub const MAX_PER_DRAW: usize = 8;

#[derive(Clone, Debug)]
struct Burst {
    script: String,
    at: Instant,
}

thread_local! {
    static LEFT: RefCell<VecDeque<Burst>> = RefCell::new(VecDeque::new());
    static RIGHT: RefCell<VecDeque<Burst>> = RefCell::new(VecDeque::new());
}

fn with_queue<R>(left_arm: bool, f: impl FnOnce(&mut VecDeque<Burst>) -> R) -> R {
    if left_arm {
        LEFT.with(|queue| f(&mut queue.borrow_mut()))
    } else {
        RIGHT.with(|queue| f(&mut queue.borrow_mut()))
    }
}

/// Java's `ParticleScripts.queue`: enqueue a burst script for an
/// arm; blank scripts and a full queue (32) drop silently.
pub fn queue(left_arm: bool, script: &str) {
    queue_at(left_arm, script, Instant::now());
}

/// [`queue`] with an explicit stamp (the draw merge's clock, for
/// deterministic tests and replays).
pub fn queue_at(left_arm: bool, script: &str, at: Instant) {
    if script.trim().is_empty() {
        return;
    }
    with_queue(left_arm, |queue| {
        if queue.len() < MAX_QUEUED {
            queue.push_back(Burst {
                script: script.trim().to_string(),
                at,
            });
        }
    });
}

/// Java's `withBursts`: the arm's own scripts plus up to 8 fresh
/// (under a second old), not-already-present queued bursts, which
/// are consumed either way. Stale bursts are discarded without
/// counting toward the 8. When nothing merges, the result equals
/// `own`.
pub fn with_bursts(left_arm: bool, own: Vec<String>) -> Vec<String> {
    with_bursts_at(left_arm, own, Instant::now())
}

/// [`with_bursts`] with an explicit clock.
pub fn with_bursts_at(left_arm: bool, own: Vec<String>, now: Instant) -> Vec<String> {
    let mut merged: Vec<String> = own;
    let mut added = 0;
    with_queue(left_arm, |queue| {
        while added < MAX_PER_DRAW {
            let Some(burst) = queue.pop_front() else {
                break;
            };
            if now.duration_since(burst.at) <= STALE && !merged.contains(&burst.script) {
                merged.push(burst.script);
                added += 1;
            }
        }
    });
    merged
}

/// Java's `clear`: both queues empty.
pub fn clear() {
    with_queue(true, |queue| queue.clear());
    with_queue(false, |queue| queue.clear());
}

/// Java's `waiting`: the arm's queued burst count.
pub fn waiting(left_arm: bool) -> usize {
    with_queue(left_arm, |queue| queue.len())
}
