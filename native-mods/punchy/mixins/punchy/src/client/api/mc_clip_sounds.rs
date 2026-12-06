//! Port of `punchy.client.api.McClipSounds`: resolving a decided
//! clip sound (`ClipSounds::Play`) into the concrete event, volume
//! and placement the host plays, following Java's `play`:
//!
//! - An **event** sound (its name is an event id) plays that event
//!   at base volume 1 — but only when the event is defined;
//!   an undefined event is skipped with a warn-once.
//! - A **file** sound (a plain name) plays the event
//!   `punchy:animationssounds/<name>` at base volume **0.25** —
//!   but only when the `.ogg` ships or that event is defined.
//! - The played volume is `base * play.volume * scale`, where
//!   `scale` is the caller's factor (the inspect volume for the
//!   inspect playback, else 1).
//! - Placement: at the listener (Java's `SimpleSoundInstance.forUI`)
//!   unless the play is positional or names a category — then it is
//!   positioned at the player's eye position on that category's
//!   source (Master when the category names none).
//!
//! The host call itself (and the event/ogg existence reads, which
//! are the client's resource state) stays in the glue; this module
//! is the decision, so tests resolve against the shipped data.

use std::collections::HashSet;
use std::sync::Mutex;

use super::clip_sounds::Play;

/// Base volume of an event sound (Java's `f = 1.0F` branch).
pub const EVENT_BASE_VOLUME: f32 = 1.0;
/// Base volume of a file sound (Java's `f = 0.25F` branch).
pub const FILE_BASE_VOLUME: f32 = 0.25;

/// A clip sound resolved to what the host is asked to play.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedSound {
    /// The sound event id to play.
    pub event_id: String,
    /// Final volume: base × the play's volume × the caller's scale.
    pub volume: f32,
    /// Final pitch (the play's pitch, already clamped by `decide`).
    pub pitch: f32,
    /// Play positioned at the player (Java's positioned
    /// `SimpleSoundInstance`) instead of at the listener (`forUI`).
    pub positional: bool,
    /// The sound category name for a positioned play, if the play
    /// named one (the glue maps it to the host's sound source,
    /// Master when it names none — Java's `source`).
    pub category: Option<String>,
}

/// The event id a file sound plays (Java's
/// `punchy:animationssounds/<name>`).
pub fn file_event_id(name: &str) -> String {
    format!("punchy:animationssounds/{}", name.trim())
}

/// Java's `McClipSounds.play`, as a decision: `event_defined`
/// answers whether a sound event id exists in the client's
/// resources, `file_available` whether a file sound's `.ogg`
/// ships. Returns `None` for the plays Java skips.
pub fn resolve(
    play: &Play,
    scale: f32,
    event_defined: impl Fn(&str) -> bool,
    file_available: impl Fn(&str) -> bool,
) -> Option<ResolvedSound> {
    if play.event {
        if !event_defined(&play.sound) {
            warn_once(
                &format!("sound:{}", play.sound),
                &format!(
                    "the sound event {} of a clip is not defined, so it was skipped",
                    play.sound
                ),
            );
            return None;
        }
        Some(ResolvedSound {
            event_id: play.sound.clone(),
            volume: EVENT_BASE_VOLUME * play.volume * scale,
            pitch: play.pitch,
            positional: play.positional || play.category.is_some(),
            category: play.category.clone(),
        })
    } else {
        let name = play.sound.trim();
        let event_id = file_event_id(name);
        if !file_available(name) && !event_defined(&event_id) {
            return None;
        }
        Some(ResolvedSound {
            event_id,
            volume: FILE_BASE_VOLUME * play.volume * scale,
            pitch: play.pitch,
            positional: play.positional || play.category.is_some(),
            category: play.category.clone(),
        })
    }
}

/// Keys already warned about (Java's `ClipSounds.WARNED` set,
/// shared with the play path).
static WARNED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Java's `ClipSounds.warnOnce`.
pub fn warn_once(key: &str, text: &str) {
    let mut guard = WARNED.lock().unwrap_or_else(|e| e.into_inner());
    let warned = guard.get_or_insert_with(HashSet::new);
    if warned.insert(key.to_string()) {
        log::warn!("Punchy: {text}");
    }
}
