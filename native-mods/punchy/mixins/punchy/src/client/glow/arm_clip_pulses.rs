//! Port of `punchy.client.glow.ArmClipPulses`: the pulse
//! channel between the animation engine and the glow/overlay
//! passes — clips drive named pulses (the cake's flame flicker,
//! an overlay's intensity) as `pulse:<channel>` entries in the
//! channel map the caller hands in each frame (fed from clip
//! channel data by the engine glue); the pulses are read by
//! name here and decay when no clip drives them.
//!
//! Stage 7 adds the class's second half below: the static clip-pulse
//! tracker (`tick` / `pulse` / `drawn` / `orphaned`) the animation
//! manager feeds each update and the glow passes read.

use std::cell::RefCell;
use std::collections::HashMap;

/// The frame's clip pulses, by channel name.
#[derive(Clone, Debug, Default)]
pub struct ArmClipPulses {
    pulses: HashMap<String, f32>,
}

impl ArmClipPulses {
    pub fn new() -> Self {
        Self::default()
    }

    /// Read a channel (0 when undriven).
    pub fn get(&self, channel: &str) -> f32 {
        self.pulses.get(channel).copied().unwrap_or(0.0)
    }

    /// Take this frame's channels: entries named
    /// `pulse:<channel>`.
    pub fn update(&mut self, channels: &HashMap<String, f32>, dt_seconds: f32) {
        let mut driven: HashMap<String, f32> = HashMap::new();
        for (name, value) in channels {
            if let Some(channel) = name.strip_prefix("pulse:") {
                driven.insert(channel.to_string(), *value);
            }
        }
        // Undriven channels decay toward 0 (Java's pulse falloff).
        let decay = (1.0 - dt_seconds * 6.0).clamp(0.0, 1.0);
        self.pulses.retain(|_, value| {
            *value *= decay;
            *value > 0.001
        });
        self.pulses.extend(driven);
    }
}

// -- The static tracker (Java's ArmClipPulses statics) ------------------

/// Java's static pulse state: the playing clip's identity and clock,
/// the last frame's movement window (`from`/`to`/`wrapped`), the
/// pulse serial (bumped per tick so each emitter fires once per
/// tick), the render frame counter and the per-arm drawn stamps.
#[derive(Default)]
struct PulseTracker {
    clip: Option<String>,
    playback: i64,
    last_time: f32,
    length: f32,
    from: f32,
    to: f32,
    wrapped: bool,
    active: bool,
    serial: i64,
    frame: i64,
    drawn: [i64; 2],
    fired: HashMap<u64, i64>,
}

thread_local! {
    static TRACKER: RefCell<PulseTracker> = RefCell::new(PulseTracker::default());
}

/// Java's `tick(name, playbackId, time, length)`: follow the playing
/// clip's clock; a `None` name clears the tracker. Movement from the
/// previous time to `time` becomes the crossing window (wrapping
/// when the clock went backwards).
pub fn tick(name: Option<&str>, playback_id: i64, time: f32, length: f32) {
    TRACKER.with(|tracker| {
        let mut tracker = tracker.borrow_mut();
        let Some(name) = name else {
            tracker.active = false;
            tracker.clip = None;
            return;
        };
        if !tracker.active
            || tracker.playback != playback_id
            || tracker.clip.as_deref() != Some(name)
        {
            tracker.from = time;
            tracker.to = time;
            tracker.wrapped = false;
        } else if time < tracker.last_time {
            tracker.from = tracker.last_time;
            tracker.to = time;
            tracker.wrapped = true;
        } else {
            tracker.from = tracker.last_time;
            tracker.to = time;
            tracker.wrapped = false;
        }
        tracker.clip = Some(name.to_string());
        tracker.playback = playback_id;
        tracker.last_time = time;
        tracker.length = length;
        tracker.active = true;
        tracker.serial += 1;
    });
}

/// Java's `playback()`: the tracked playback id (0 when cleared).
pub fn playback() -> i64 {
    TRACKER.with(|tracker| tracker.borrow().playback)
}

/// Java's name match: equal ignoring case, or the playing clip's
/// `_right` / `_left` hand suffix stripped.
fn names_match(playing: &str, asked: &str) -> bool {
    if playing.eq_ignore_ascii_case(asked) {
        return true;
    }
    for suffix in ["_right", "_left"] {
        if playing.len() > suffix.len()
            && playing[playing.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
        {
            return playing[..playing.len() - suffix.len()].eq_ignore_ascii_case(asked);
        }
    }
    false
}

/// Java's `pulse(emitter, name, timecode)`: true when the playing
/// clip's clock crossed `timecode` this tick under `name`. The
/// Moments system is consulted first (a mod-defined moment of the
/// same name fires the pulse), and each emitter fires at most once
/// per tick serial.
pub fn pulse(emitter: u64, name: &str, timecode: f32) -> bool {
    if crate::client::api::moments::pulsed(emitter, name) {
        return true;
    }
    TRACKER.with(|tracker| {
        let mut tracker = tracker.borrow_mut();
        if !tracker.active {
            return false;
        }
        let Some(clip) = tracker.clip.clone() else {
            return false;
        };
        if !names_match(&clip, name) {
            return false;
        }
        let time = if tracker.length > 0.0 {
            timecode.clamp(0.0, tracker.length)
        } else {
            timecode.max(0.0)
        };
        let crossed = if tracker.wrapped {
            time > tracker.from || time <= tracker.to
        } else {
            time > tracker.from && time <= tracker.to
        };
        if !crossed || tracker.fired.get(&emitter).copied() == Some(tracker.serial) {
            return false;
        }
        let serial = tracker.serial;
        tracker.fired.insert(emitter, serial);
        true
    })
}

/// Java's `frame()`: advance the render frame counter.
pub fn frame() {
    TRACKER.with(|tracker| tracker.borrow_mut().frame += 1);
}

/// Java's `drawn(arm)`: stamp an arm as drawn this frame.
pub fn drawn(arm: usize) {
    TRACKER.with(|tracker| {
        let mut tracker = tracker.borrow_mut();
        if arm < tracker.drawn.len() {
            let frame = tracker.frame;
            tracker.drawn[arm] = frame;
        }
    });
}

/// Java's `orphaned(arm)`: the arm was not drawn last frame either.
pub fn orphaned(arm: usize) -> bool {
    TRACKER.with(|tracker| {
        let tracker = tracker.borrow();
        arm < tracker.drawn.len() && tracker.drawn[arm] < tracker.frame - 1
    })
}

/// Java's `reset()`: clear the whole tracker.
pub fn reset() {
    TRACKER.with(|tracker| *tracker.borrow_mut() = PulseTracker::default());
}
