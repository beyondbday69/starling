//! Port of `punchy.client.api.ArmClaims`: whether another mod has
//! claimed an arm (a registered `claimArm` condition holds), so
//! Punchy leaves that arm alone. Answers are cached per arm for
//! 1 ms (Java's `KEEP_NANOS`) — claims are asked several times per
//! frame and the conditions may be expensive.
//!
//! Divergences: Java resolved the local player through
//! `GameFacts` when its caller had none; the port's callers pass
//! the current `PlayerSnapshot` (host data as a parameter, as
//! everywhere in this crate). Java's per-callback `Budget` timing
//! is the registry core's concern; a panicking callback is caught
//! and its registration dropped, as Java dropped it on
//! `RuntimeException | LinkageError`.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use crate::client::api::kinds;
use crate::client::state::snapshot::PlayerSnapshot;

/// Java's `KEEP_NANOS`: how long a per-arm answer is reused.
const KEEP: Duration = Duration::from_millis(1);

struct Cache {
    claimed: [bool; 2],
    at: [Option<Instant>; 2],
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache {
        claimed: [false, false],
        at: [None, None],
    });
}

/// Java's `ArmClaims.claimed(arms)`: `arms` is a bitmask (bit 0 =
/// left arm, bit 1 = right arm); true when any named arm is
/// claimed.
pub fn claimed(arms: i32, player: &PlayerSnapshot) -> bool {
    (arms & 1) != 0 && claimed_arm(true, player) || (arms & 2) != 0 && claimed_arm(false, player)
}

/// Java's `ArmClaims.claimedArm`: the first counting `claimArm`
/// condition that holds claims the arm.
pub fn claimed_arm(left_arm: bool, player: &PlayerSnapshot) -> bool {
    if kinds::ARM_CLAIMS.is_empty() {
        return false;
    }
    let i = if left_arm { 0 } else { 1 };
    let now = Instant::now();
    let cached = CACHE.with(|cache| {
        let cache = cache.borrow();
        match cache.at[i] {
            Some(at) if now.duration_since(at) < KEEP => Some(cache.claimed[i]),
            _ => None,
        }
    });
    if let Some(flag) = cached {
        return flag;
    }
    let support = crate::current_config().built_in_mod_support_effective();
    let mut flag = false;
    for reg in kinds::ARM_CLAIMS.list().iter() {
        if !reg.counts(support) {
            continue;
        }
        let result = catch_unwind(AssertUnwindSafe(|| (reg.value)(player, left_arm)));
        match result {
            Ok(true) => {
                flag = true;
                break;
            }
            Ok(false) => {}
            Err(_) => kinds::ARM_CLAIMS.drop_reg(reg),
        }
    }
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.claimed[i] = flag;
        cache.at[i] = Some(now);
    });
    flag
}

/// Java's `ArmClaims.clear`: forget both cached answers (called
/// on reload / world leave, with the other API caches).
pub fn clear() {
    CACHE.with(|cache| cache.borrow_mut().at = [None, None]);
}
