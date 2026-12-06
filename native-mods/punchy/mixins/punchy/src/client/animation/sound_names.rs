//! Port of `punchy.client.animation.SoundNames`: whether an animation
//! sound name may be played. A name is the path of an `.ogg` under
//! `assets/punchy/sounds/animationssounds` using only `a-z 0-9 / . _ -`, or,
//! with exactly one colon not at either end, the id of a sound event.
//! A null/blank name is playable (it means "no sound"). Invalid names are
//! warned about once each, as in Java.

use std::collections::HashSet;
use std::sync::Mutex;

/// Names already warned about (Java's concurrent `WARNED` set).
static WARNED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Java's `SoundNames.playable`.
pub fn playable(name: Option<&str>) -> bool {
    let Some(name) = name else {
        return true;
    };
    if name.trim().is_empty() {
        return true;
    }
    let s = name.trim();
    let colon = s.find(':');
    let mut ok = match colon {
        Some(i) => i != 0 && i != s.len() - 1 && !s[i + 1..].contains(':'),
        None => true,
    };
    if ok {
        for (j, c) in s.char_indices() {
            ok = c.is_ascii_lowercase()
                || c.is_ascii_digit()
                || c == '.'
                || c == '_'
                || c == '-'
                || (c == '/' && (colon.is_none() || j > colon.unwrap()))
                || (c == ':' && colon == Some(j));
            if !ok {
                break;
            }
        }
    }
    if !ok {
        let mut guard = WARNED.lock().unwrap_or_else(|e| e.into_inner());
        let warned = guard.get_or_insert_with(HashSet::new);
        if warned.insert(s.to_string()) {
            log::warn!(
                "Punchy: skipped the animation sound \"{s}\". A sound name is the path of an .ogg file under assets/punchy/sounds/animationssounds and can only use a-z, 0-9, /, ., _ and -; with a namespace and one colon it is the id of a sound event."
            );
        }
    }
    ok
}
