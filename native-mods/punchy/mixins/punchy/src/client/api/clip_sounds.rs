//! Port of `punchy.client.api.ClipSounds`: turning a stored clip
//! sound entry into a play decision.
//!
//! A stored entry is a sound name plus optional playback options
//! appended after `|`: `v=` volume, `p=` pitch, `r=` pitch range
//! (a random ± offset applied at decide time), `c=` sound category,
//! `a=` positional flag — the encoding `withOptions` produces from a
//! sound-effect object that carries those fields next to `effect`.
//!
//! Stage 7 adds the API sound routes (`Kinds.SOUND_ROUTES`) that can
//! rewrite a decision — the first counting route that answers wins,
//! exactly Java's loop in `ClipSounds.decide` (ClipSounds.java:109–120) —
//! and `playBinding`, the moment-binding sound player the moments
//! module's sound hook is installed with.

use std::rc::Rc;

use serde_json::{Map, Value};

use super::super::animation::sound_names;
use super::{api_registry, engine, kind, kinds, moments};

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

/// Java's `ClipSounds.decide` without a clip name (the model-part
/// path). `pitch_roll` is the caller's random draw in [-1, 1] for
/// the pitch-range option (Java draws from `ThreadLocalRandom`);
/// pass 0 for no spread.
pub fn decide(stored: &str, left_arm: bool, pitch_roll: f64) -> Option<Play> {
    decide_for_clip(stored, None, left_arm, pitch_roll)
}

/// Java's `ClipSounds.decide`: parse the stored entry's options,
/// run the sound-route loop (the first counting route that answers
/// may veto the sound, rename it to an event id, and scale its
/// volume/pitch), then decide playability.
pub fn decide_for_clip(
    stored: &str,
    clip: Option<&str>,
    left_arm: bool,
    pitch_roll: f64,
) -> Option<Play> {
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
    // Java's sound-route loop (ClipSounds.java:109–120): the first
    // counting route returning a sound decides; `none` vetoes.
    let mut routed_name = name.to_string();
    if !kinds::SOUND_ROUTES.is_empty() {
        let built_in = api_registry::built_in_mod_support();
        for reg in kinds::SOUND_ROUTES.list() {
            if !reg.counts(built_in) {
                continue;
            }
            let routed = kind::call(&kinds::SOUND_ROUTES, &reg, |route| {
                route(&routed_name, clip.unwrap_or(""), left_arm)
            });
            if let Some(Some(sound)) = routed {
                if sound.is_none() {
                    return None;
                }
                if let Some(id) = sound.event_id().filter(|id| !id.trim().is_empty()) {
                    routed_name = id.trim().to_string();
                }
                if !sound.volume_factor().is_nan() {
                    volume *= sound.volume_factor().max(0.0);
                }
                if !sound.pitch_factor().is_nan() {
                    pitch *= sound.pitch_factor().max(0.0);
                }
                break;
            }
        }
    }
    if pitch_range > 0.0 {
        pitch += (pitch_roll.clamp(-1.0, 1.0) as f32) * pitch_range;
    }
    if !sound_names::playable(Some(&routed_name)) {
        return None;
    }
    Some(Play {
        event: routed_name.find(':').is_some_and(|i| i > 0),
        sound: routed_name,
        volume: volume.max(0.0),
        pitch: pitch.clamp(0.05, 4.0),
        category,
        positional,
    })
}

/// Java's `ClipSounds.playBinding`: play a moment binding's sound —
/// a primitive string directly, an object through the same `encode`
/// `withOptions` uses (falling back to its raw `effect`). The
/// decided play goes to the engine bridge, whose `play_sound`
/// records it for the glue (the Stage 6 playback path). Java draws
/// its pitch-range roll randomly; the port uses the midpoint roll
/// 0, the deterministic choice the rest of the port's binding paths
/// make.
pub fn play_binding(sound: &Value, clip: Option<&str>, main_hand: bool) {
    let stored = match sound {
        Value::String(text) => Some(text.clone()),
        Value::Object(object) => encode(object).or_else(|| {
            object
                .get("effect")
                .and_then(Value::as_str)
                .map(str::to_string)
        }),
        _ => None,
    };
    let Some(stored) = stored else { return };
    if let Some(play) = decide_for_clip(&stored, clip, !main_hand, 0.0) {
        if let Some(bridge) = engine::bridge() {
            bridge.play_sound(&play);
        }
    }
}

/// Install the moments module's sound hook with [`play_binding`]
/// (Java's `Moments` calls `ClipSounds.playBinding` directly; the
/// port's moments module takes the player as a hook, installed by
/// the client entry / glue).
pub fn install_moments_sound_hook() {
    moments::set_sound_hook(Some(Rc::new(|sound, clip, main_hand| {
        play_binding(sound, clip, main_hand);
    })));
}

/// Java's `ClipSounds.withOptions`: for every sound-effect object in
/// `effects` that carries playback options next to its `effect`,
/// rewrite the effect string with the options appended (`effect`
/// plus `|v=…|p=…|r=…|c=…|a=…`, in that order). Returns the updated
/// object, or `None` when nothing changed (Java returns null).
/// The loaders apply this as a pre-pass over `sound_effects`
/// (Stage 7), and `decide` is its reader.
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
