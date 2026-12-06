//! Port of `punchy.client.api.ClipSounds`: turning a stored clip
//! sound entry into a play decision.
//!
//! A stored entry is a sound name plus optional playback options
//! appended after `|`: `v=` volume, `p=` pitch, `r=` pitch range
//! (a random ± offset applied at decide time), `c=` sound category,
//! `a=` positional flag — the encoding `withOptions` produces from a
//! sound-effect object that carries those fields next to `effect`.
//!
//! Not ported: the API sound routes (`Kinds.SOUND_ROUTES`) that can
//! rewrite a decision — they are Stage 7's API surface, and with no
//! routes registered Java's route loop is a no-op, which is what
//! this port reproduces. Java's `playBinding` (moment bindings) is
//! likewise Stage 7.

use serde_json::{Map, Value};

use super::super::animation::sound_names;

/// One decided clip sound (Java's `ClipSounds.Play`).
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    /// The sound's name: an `.ogg` path under
    /// `assets/punchy/sounds/animationssounds`, or, when `event` is
    /// set, a sound event id.
    pub sound: String,
    /// The name is a sound event id (it contains a `:`).
    pub event: bool,
    /// Volume factor, at least 0 (Java clamps the product later).
    pub volume: f32,
    /// Pitch, clamped to [0.05, 4].
    pub pitch: f32,
    /// The requested sound category name, if any (`c=`).
    pub category: Option<String>,
    /// Play positioned at the player instead of at the listener
    /// (`a=true`).
    pub positional: bool,
}

/// Java's `ClipSounds.decide`, minus the Stage 7 sound routes.
/// `pitch_roll` is the caller's random draw in [-1, 1] for the
/// pitch-range option (Java draws from `ThreadLocalRandom`); pass
/// 0 for no spread.
pub fn decide(stored: &str, left_arm: bool, pitch_roll: f64) -> Option<Play> {
    let _ = left_arm; // Only the (Stage 7) sound routes read the arm.
    if stored.trim().is_empty() {
        return None;
    }
    let mut name = stored;
    let mut volume = 1.0_f32;
    let mut pitch = 1.0_f32;
    let mut pitch_range = 0.0_f32;
    let mut category: Option<String> = None;
    let mut positional = false;
    if let Some(i) = stored.find('|') {
        name = &stored[..i];
        for part in stored[i + 1..].split('|') {
            let Some(j) = part.find('=') else { continue };
            if j < 1 {
                continue;
            }
            let (key, value) = (&part[..j], &part[j + 1..]);
            match key {
                "v" => volume = number(value, volume),
                "p" => pitch = number(value, pitch),
                "r" => pitch_range = number(value, 0.0).abs(),
                "c" => category = Some(value.to_string()),
                "a" => positional = value.eq_ignore_ascii_case("true") || value == "1",
                _ => {}
            }
        }
    }
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    if pitch_range > 0.0 {
        pitch += (pitch_roll.clamp(-1.0, 1.0) as f32) * pitch_range;
    }
    if !sound_names::playable(Some(name)) {
        return None;
    }
    Some(Play {
        event: name.find(':').is_some_and(|i| i > 0),
        sound: name.to_string(),
        volume: volume.max(0.0),
        pitch: pitch.clamp(0.05, 4.0),
        category,
        positional,
    })
}

/// Java's `ClipSounds.withOptions`: for every sound-effect object in
/// `effects` that carries playback options next to its `effect`,
/// rewrite the effect string with the options appended (`effect`
/// plus `|v=…|p=…|r=…|c=…|a=…`, in that order). Returns the updated
/// object, or `None` when nothing changed (Java returns null).
/// The loaders do not apply this yet (Stage 7, as in Stage 1's
/// notes); it is ported here because `decide` is its reader.
pub fn with_options(effects: &Map<String, Value>) -> Option<Map<String, Value>> {
    let mut out: Option<Map<String, Value>> = None;
    for (key, value) in effects {
        let Some(obj) = value.as_object() else {
            continue;
        };
        if let Some(encoded) = encode(obj) {
            let copy = out.get_or_insert_with(|| effects.clone());
            if let Some(entry) = copy.get_mut(key).and_then(Value::as_object_mut) {
                entry.insert("effect".to_string(), Value::String(encoded));
            }
        }
    }
    out
}

/// Java's `encode`: the effect name with its present options
/// appended, or `None` when the object has no usable `effect` or
/// carries no options.
fn encode(obj: &Map<String, Value>) -> Option<String> {
    let effect = obj.get("effect")?.as_str()?;
    if effect.trim().is_empty() {
        return None;
    }
    let mut out = effect.trim().to_string();
    let mut any = false;
    for (field, code) in [
        ("volume", "v"),
        ("pitch", "p"),
        ("pitch_range", "r"),
        ("category", "c"),
        ("positional", "a"),
    ] {
        let Some(raw) = obj.get(field) else { continue };
        let Some(text) = (match raw {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            _ => None,
        }) else {
            continue;
        };
        let text = text.trim();
        if !text.is_empty() && !text.contains('|') {
            out.push('|');
            out.push_str(code);
            out.push('=');
            out.push_str(text);
            any = true;
        }
    }
    any.then_some(out)
}

/// Java's `number`: parse a float, keeping the fallback on failure.
fn number(text: &str, fallback: f32) -> f32 {
    text.trim().parse::<f32>().unwrap_or(fallback)
}
