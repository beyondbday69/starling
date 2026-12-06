//! Port of `punchy.client.api.DisplayCaches`: the three display
//! caches' rebuild bookkeeping after a resource reload.
//!
//! Each cache (vanilla third-person displays, pack displays,
//! item definitions) is rebuilt lazily: after `reloaded()`, a
//! cache is `pending` until it reports `cleared()` — and a cache
//! that only half-cleared (Java's two-phase `generation * 2`
//! counter: first `cleared` moves it to the odd "in progress"
//! value) stays pending only until 3 seconds have passed since
//! the reload, after which the half-done rebuild is abandoned
//! and the cache counts as pending again for a fresh attempt.
//! The exact counter arithmetic is Java's.
//!
//! Java's `reloaded()` also forgets the keyframe-channel cache
//! and the world-trigger memo; both exist in this port and both
//! are forgotten by `reloaded` below.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Cache indices (Java's `VANILLA_THIRD_PERSON` / `PACK_DISPLAYS`
/// / `ITEM_DEFINITIONS`).
pub const VANILLA_THIRD_PERSON: usize = 0;
pub const PACK_DISPLAYS: usize = 1;
pub const ITEM_DEFINITIONS: usize = 2;

const AGAIN_AFTER: Duration = Duration::from_nanos(3_000_000_000);

struct State {
    generation: i64,
    reloaded_at: Instant,
    done: [i64; 3],
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(|| State {
        generation: 0,
        reloaded_at: Instant::now(),
        done: [0; 3],
    });
    f(state)
}

/// Java's `reloaded()`: a resource reload happened; every cache
/// is stale again.
pub fn reloaded() {
    with_state(|state| {
        state.reloaded_at = Instant::now();
        state.generation += 1;
    });
    crate::client::animation::keyframe_channels::forget();
    super::world_trigger_memo::forget();
}

/// Java's `pending(cache)`: the cache still owes a rebuild for
/// the current generation.
pub fn pending(cache: usize) -> bool {
    with_state(|state| {
        let i = state.generation * 2;
        let j = state.done[cache];
        if j == i {
            false
        } else {
            j != i - 1 || state.reloaded_at.elapsed() > AGAIN_AFTER
        }
    })
}

/// Java's `cleared(cache)`: one rebuild phase of the cache
/// finished (two phases complete the generation).
pub fn cleared(cache: usize) {
    with_state(|state| {
        let i = state.generation * 2;
        state.done[cache] = if state.done[cache] == i - 1 { i } else { i - 1 };
    });
}
