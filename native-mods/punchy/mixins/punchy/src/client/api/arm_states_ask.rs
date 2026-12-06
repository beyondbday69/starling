//! Port of `punchy.client.api.ArmStatesAsk`: the per-arm surface
//! states other mods report (`armStates` looks) — burn and frost
//! amounts and the mud stage — plus the `hotItems` test for held
//! stacks. Asks are cached per arm for 1 ms (Java's
//! `KEEP_NANOS`), and the looks accumulate into one
//! `ArmStates` by max, as Java's `Out` did.
//!
//! Divergences: Java resolved the local player through
//! `GameFacts` when its caller passed none; the port's callers
//! pass the current `PlayerSnapshot`. Java's per-callback
//! `Budget` timing is the registry core's concern; a panicking
//! look is caught and dropped, as in Java.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use crate::api::punchy_api::ArmStates;
use crate::client::api::kinds;
use crate::client::state::snapshot::{ItemSnapshot, PlayerSnapshot};

/// Java's `KEEP_NANOS`.
const KEEP: Duration = Duration::from_millis(1);

struct Cache {
    burn: [f32; 2],
    frost: [f32; 2],
    mud: [i32; 2],
    at: [Option<Instant>; 2],
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache {
        burn: [0.0, 0.0],
        frost: [0.0, 0.0],
        mud: [0, 0],
        at: [None, None],
    });
}

/// Java's `ask`: refresh one arm's cached states when the cache
/// has aged out, running every counting `armStates` look into a
/// fresh accumulator.
fn ask(player: &PlayerSnapshot, left_arm: bool) {
    let i = if left_arm { 0 } else { 1 };
    let now = Instant::now();
    let fresh = CACHE
        .with(|cache| matches!(cache.borrow().at[i], Some(at) if now.duration_since(at) < KEEP));
    if fresh {
        return;
    }
    let mut out = ArmStates::default();
    if !kinds::ARM_STATES.is_empty() {
        let support = crate::current_config().built_in_mod_support_effective();
        for reg in kinds::ARM_STATES.list().iter() {
            if !reg.counts(support) {
                continue;
            }
            let result = catch_unwind(AssertUnwindSafe(|| (reg.value)(player, left_arm, &mut out)));
            if result.is_err() {
                kinds::ARM_STATES.drop_reg(reg);
            }
        }
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.at[i] = Some(now);
        cache.burn[i] = out.burn;
        cache.frost[i] = out.frost;
        cache.mud[i] = out.mud;
    });
}

/// Java's `ArmStatesAsk.burn`: the arm's burn amount, 0..1.
pub fn burn(player: &PlayerSnapshot, left_arm: bool) -> f32 {
    if kinds::ARM_STATES.is_empty() {
        return 0.0;
    }
    ask(player, left_arm);
    CACHE.with(|cache| cache.borrow().burn[if left_arm { 0 } else { 1 }])
}

/// Java's `ArmStatesAsk.mud`: the arm's mud stage, 0..3.
pub fn mud(player: &PlayerSnapshot, left_arm: bool) -> i32 {
    if kinds::ARM_STATES.is_empty() {
        return 0;
    }
    ask(player, left_arm);
    CACHE.with(|cache| cache.borrow().mud[if left_arm { 0 } else { 1 }])
}

/// Java's `ArmStatesAsk.frost`: the worse frost amount of the
/// two arms.
pub fn frost(player: &PlayerSnapshot) -> f32 {
    if kinds::ARM_STATES.is_empty() {
        return 0.0;
    }
    ask(player, true);
    ask(player, false);
    CACHE.with(|cache| {
        let cache = cache.borrow();
        cache.frost[0].max(cache.frost[1])
    })
}

/// Java's `ArmStatesAsk.hotItem`: any counting `hotItems`
/// predicate accepts the stack.
pub fn hot_item(stack: &ItemSnapshot) -> bool {
    if kinds::HOT_ITEMS.is_empty() {
        return false;
    }
    let support = crate::current_config().built_in_mod_support_effective();
    for reg in kinds::HOT_ITEMS.list().iter() {
        if !reg.counts(support) {
            continue;
        }
        let result = catch_unwind(AssertUnwindSafe(|| (reg.value)(stack)));
        match result {
            Ok(true) => return true,
            Ok(false) => {}
            Err(_) => kinds::HOT_ITEMS.drop_reg(reg),
        }
    }
    false
}

/// Java's `ArmStatesAsk.clear`.
pub fn clear() {
    CACHE.with(|cache| cache.borrow_mut().at = [None, None]);
}
