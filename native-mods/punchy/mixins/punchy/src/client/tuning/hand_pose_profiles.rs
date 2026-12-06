//! Port of `punchy.client.tuning.HandPoseProfiles`: persistence of
//! the hand editor's pose profiles, keyed by the config profile name
//! (Java saves them alongside the config profile of the same name).

use std::sync::Mutex;

static LAST_SAVED: Mutex<Option<String>> = Mutex::new(None);

/// Record a save under `name` (the glue performs the file write
/// through the host's setting store; this is the in-memory half).
pub fn save_name(name: &str) {
    if let Ok(mut slot) = LAST_SAVED.lock() {
        *slot = Some(name.to_string());
    }
}

/// The most recently saved profile name, if any.
pub fn last_saved() -> Option<String> {
    LAST_SAVED.lock().ok().and_then(|slot| slot.clone())
}

/// The store key the glue persists a profile's shifts under.
pub fn store_key(name: &str) -> String {
    format!("hand_poses/{name}.json")
}
