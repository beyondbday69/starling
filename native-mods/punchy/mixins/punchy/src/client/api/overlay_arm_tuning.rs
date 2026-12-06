//! Port of `punchy.client.api.OverlayArmTuning`: while the swim
//! overlay clip carries the `disable_arm_tuning` token, the
//! *other* arm's tuning (the procedural arm physics applied to
//! the non-swimming arm) is suppressed — eased out over 0.1 s
//! rather than cut, and eased back in when the token lifts or
//! the overlay blends out.
//!
//! Java read the swim `PoseHandler` directly; the port takes the
//! handler's relevant state as data ([`SwimFacts`], which the
//! caller builds from the handler: `is_effect_active(TOKEN,
//! current_time)`, `is_playing`, `is_blend_out_active`, the
//! blend-out progress at the partial tick, the dual-handed
//! window and the active arm). Java's failure path (a
//! `RuntimeException` from the handler reads) returned full
//! keep; the port's equivalent is passing `None` for the facts.
//! Java's `with` returned a shared static matrix it had just
//! overwritten; the port returns the copy by value.

use std::cell::RefCell;
use std::time::Instant;

use crate::client::animation::data::mat4::Mat4;
use crate::client::state::snapshot::Arm;

/// The clip token that suppresses the other arm's tuning (Java's
/// `TOKEN`; an internal clip-effect name, not user-facing text).
pub const TOKEN: &str = "disable_arm_tuning";

/// Java's `EASE`: seconds for the keep factor to cross its full
/// range.
const EASE: f32 = 0.1;

/// The swim handler's state the target computation reads, as
/// data (see the module note).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwimFacts {
    /// A clip is loaded on the swim handler at all.
    pub has_clip: bool,
    /// The clip's `disable_arm_tuning` token is active now.
    pub token_active: bool,
    /// The handler is playing.
    pub playing: bool,
    /// A blend-out is in progress.
    pub blend_out: bool,
    /// Java's `getBlendOutProgress(partialTick)` for this frame.
    pub blend_out_progress: f32,
    /// Java's `isCurrentDualHandedActive`.
    pub dual_handed: bool,
    /// Java's `getActiveArm`, when the clip drives one arm.
    pub active_arm: Option<Arm>,
}

struct State {
    keep: [f32; 2],
    at: [Option<Instant>; 2],
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        keep: [1.0, 1.0],
        at: [None, None],
    });
}

/// Java's `OverlayArmTuning.keep`: how much of this arm's tuning
/// survives this frame — 1 is untouched, 0 fully suppressed —
/// eased toward the target at the `EASE` rate. `_partial_tick`
/// is kept for signature parity; the blend-out progress it fed
/// in Java arrives inside `facts`.
pub fn keep(left_arm: bool, _partial_tick: f32, facts: Option<&SwimFacts>) -> f32 {
    let i = if left_arm { 0 } else { 1 };
    let goal = target(left_arm, facts);
    let now = Instant::now();
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let step = match state.at[i] {
            None => 1.0,
            Some(at) => {
                let step = now.duration_since(at).as_secs_f32() / EASE;
                if !(step >= 0.0) || step > 1.0 {
                    1.0
                } else {
                    step
                }
            }
        };
        state.at[i] = Some(now);
        let current = state.keep[i];
        let next = if goal > current {
            goal.min(current + step)
        } else {
            goal.max(current - step)
        };
        state.keep[i] = next;
        next
    })
}

/// Java's `target`: 0 while the token suppresses this arm, the
/// blend-out progress while the overlay is leaving, else 1.
pub fn target(left_arm: bool, facts: Option<&SwimFacts>) -> f32 {
    let Some(facts) = facts else {
        return 1.0;
    };
    if !facts.has_clip {
        return 1.0;
    }
    if !facts.blend_out && !facts.playing {
        return 1.0;
    }
    if !facts.token_active {
        return 1.0;
    }
    if !facts.dual_handed {
        if let Some(active) = facts.active_arm {
            // Java: the active arm is the *other* arm → this arm
            // is not the suppressed one.
            if (active == Arm::Left) != left_arm {
                return 1.0;
            }
        }
    }
    if facts.blend_out {
        facts.blend_out_progress.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Java's `OverlayArmTuning.with`: the pose the tuning applies
/// to (Java copied it into a shared static and returned the
/// static; the port returns the copy).
pub fn with(pose: &Mat4) -> Mat4 {
    *pose
}

/// Forget the eased keep factors (world leave / reload); Java
/// kept this state for the session, so this exists for tests and
/// the API clear pass.
pub fn clear() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.keep = [1.0, 1.0];
        state.at = [None, None];
    });
}
