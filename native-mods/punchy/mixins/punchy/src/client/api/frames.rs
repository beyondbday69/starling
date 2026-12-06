//! Port of `punchy.client.api.Frames`: the frame-boundary
//! dispatch — at frame start the pass counter advances and the
//! arm poses open a frame; at frame end they close it; either way
//! the registered frame listeners of that phase run (through
//! `kind::call`, which owns the busy/budget/drop bookkeeping, as
//! at Java's call sites).

use std::cell::Cell;

use super::{api_registry, arm_poses, kind, kinds};

thread_local! {
    static PASS: Cell<i64> = const { Cell::new(0) };
}

/// The current frame pass (Java's `pass`, incremented at every
/// frame start).
pub fn pass() -> i64 {
    PASS.with(|pass| pass.get())
}

/// Java's `Frames.run(start, partialTick)`.
pub fn run(start: bool, partial_tick: f32) {
    if start {
        PASS.with(|pass| pass.set(pass.get() + 1));
        arm_poses::frame_start(partial_tick);
    } else {
        arm_poses::frame_end();
    }
    let current = pass();
    let listeners = if start {
        &kinds::FRAME_START
    } else {
        &kinds::FRAME_END
    };
    if listeners.is_empty() {
        return;
    }
    let built_in = api_registry::built_in_mod_support();
    for reg in listeners.list() {
        if reg.counts(built_in) {
            kind::call(listeners, &reg, |listener| {
                listener(partial_tick, current);
            });
        }
    }
}
