//! Port of `punchy.client.api.HeldKeys`: held triggerable
//! keys — when a clip was started by a key binding that is
//! *held*, the pose keeps looping while the key stays down and
//! ends in the configured way when it is released.
//!
//! Java reads the binding's `KeyMapping.isDown()` reflectively
//! out of `TriggerableKeybinds.BINDINGS` (and permanently gives
//! up, warning once, when the reflection fails). The port takes
//! the key state as the `is_down` argument of `tick` — the glue
//! owns the real key mappings — and the pose through the
//! `PoseHold` trait, which is the slice of `PoseHandler` this
//! class touches. A glue-side read failure is reported through
//! `mark_unreadable`, which reproduces Java's `unreadable`
//! latch: held keys then end at once, as in Java.
//!
//! Java's statics become module state in a `thread_local`.

use std::cell::RefCell;

use serde_json::Value;

/// The slice of the pose handler `HeldKeys` drives (Java's
/// `PoseHandler` calls): the current playback's identity and
/// lifecycle.
pub trait PoseHold {
    /// Java's `getPlaybackId()`.
    fn playback_id(&self) -> i64;
    /// Java's `isPlaying()`.
    fn is_playing(&self) -> bool;
    /// Java's `setLooping(true)`.
    fn set_looping(&mut self, looping: bool);
    /// Java's `releaseHold()`: end a last-frame hold.
    fn release_hold(&mut self);
    /// Java's `stop()`: stop immediately.
    fn stop(&mut self);
    /// Java's `requestStopAfterCurrent()`: stop after the
    /// current loop finishes.
    fn request_stop_after_current(&mut self);
}

#[derive(Default)]
struct State {
    binding: Option<String>,
    stop_immediate: bool,
    holds_last_frame: bool,
    playback: i64,
    unreadable: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Java's `isOn(JsonElement)`: a JSON value counts as "on" when
/// it is the boolean true or the string `"true"` (any case);
/// every other value (including non-primitives and null) is
/// off.
pub fn is_on(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

/// Java's `started(bindingId, immediate, lastFrame)`: a held
/// clip started. `playback` is the pose handler's current
/// playback id (Java reads it from the handler); when there is
/// no handler or no binding, nothing is tracked.
pub fn started(binding_id: Option<&str>, immediate: bool, last_frame: bool, playback: Option<i64>) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if let (Some(id), Some(playback)) = (binding_id, playback) {
            state.binding = Some(id.to_string());
            state.stop_immediate = immediate;
            state.holds_last_frame = last_frame;
            state.playback = playback;
        } else {
            state.binding = None;
        }
    });
}

/// Java's `tick()`: advance the held-key tracking against the
/// current pose. `pose` is the live pose handler (`None` =
/// Java's null handler); `is_down` answers a binding's key
/// state (the glue's key mappings).
pub fn tick(pose: Option<&mut dyn PoseHold>, is_down: &dyn Fn(&str) -> bool) {
    let tracked = STATE.with(|state| {
        let state = state.borrow();
        state.binding.as_ref().map(|binding| {
            (
                binding.clone(),
                state.stop_immediate,
                state.holds_last_frame,
                state.playback,
                state.unreadable,
            )
        })
    });
    let Some((binding, stop_immediate, holds_last_frame, playback, unreadable)) = tracked else {
        return;
    };
    let Some(pose) = pose else {
        forget();
        return;
    };
    if pose.playback_id() != playback || !pose.is_playing() {
        forget();
        return;
    }
    if !unreadable && is_down(&binding) {
        if !holds_last_frame {
            pose.set_looping(true);
        }
        return;
    }
    forget();
    if holds_last_frame {
        pose.release_hold();
    } else if stop_immediate {
        pose.stop();
    } else {
        pose.request_stop_after_current();
    }
}

/// Latch the unreadable state (Java sets it when the reflective
/// key read fails, and warns there; the glue warns at its read
/// site and calls this).
pub fn mark_unreadable() {
    STATE.with(|state| state.borrow_mut().unreadable = true);
}

/// Java's `forget()`: stop tracking any binding.
pub fn forget() {
    STATE.with(|state| state.borrow_mut().binding = None);
}
