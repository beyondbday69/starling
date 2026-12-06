//! Port of `punchy.client.api.MovementScales`: the per-channel
//! movement speed scales other mods register (`movementScale`).
//! Once a tick the registered scales are multiplied together per
//! channel, clamped to [0, 2], and handed to the engine bridge;
//! when the last registration goes away the factors are reset to
//! all-1 once and the bridge is told, so a removed mod cannot
//! leave the player slowed forever.
//!
//! Divergence: Java's sink was `EngineBridge::movementScales`;
//! the port takes the sink as a callback parameter (the engine
//! group owns the bridge). A panicking scale is dropped, as Java
//! dropped it on `RuntimeException | LinkageError`; non-finite
//! scales are ignored per channel, as in Java.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::client::api::kinds;

/// The channel names, in factor order (Java's `CHANNELS`).
pub const CHANNELS: [&str; 8] = [
    "walk", "sprint", "jump", "idle", "look", "yaw_lag", "fall", "flight",
];

/// Channel indices Java named.
pub const SPRINT: usize = 1;
pub const FALL: usize = 6;
pub const FLIGHT: usize = 7;

struct State {
    factors: [f32; 8],
    active: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        factors: [1.0; 8],
        active: false,
    });
}

/// Java's `MovementScales.tick`: recompute the factors and push
/// them to `apply` (the bridge's `movementScales`).
pub fn tick(apply: &mut dyn FnMut([f32; 8])) {
    if kinds::MOVEMENT_SCALE.is_empty() {
        let was_active = STATE.with(|state| {
            let mut state = state.borrow_mut();
            let was = state.active;
            if was {
                state.factors = [1.0; 8];
                state.active = false;
            }
            was
        });
        if was_active {
            apply([1.0; 8]);
        }
        return;
    }
    let support = crate::current_config().built_in_mod_support_effective();
    let regs = kinds::MOVEMENT_SCALE.list();
    let mut factors = [1.0f32; 8];
    for (i, channel) in CHANNELS.iter().enumerate() {
        let mut f = 1.0f32;
        for reg in regs.iter() {
            if !reg.counts(support) {
                continue;
            }
            let result = catch_unwind(AssertUnwindSafe(|| (reg.value)(channel)));
            match result {
                Ok(value) => {
                    if value.is_finite() {
                        f *= value;
                    }
                }
                Err(_) => kinds::MOVEMENT_SCALE.drop_reg(reg),
            }
        }
        factors[i] = f.clamp(0.0, 2.0);
    }
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.factors = factors;
        state.active = true;
    });
    apply(factors);
}

/// Java's `MovementScales.factor`: the last computed factor for a
/// channel (1.0 before the first tick and after `clear`).
pub fn factor(channel: usize) -> f32 {
    STATE.with(|state| state.borrow().factors[channel])
}

/// Java's `MovementScales.clear`.
pub fn clear() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.factors = [1.0; 8];
        state.active = false;
    });
}
