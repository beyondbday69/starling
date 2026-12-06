//! Port of `punchy.client.gui.MissingAnimationPackState`: whether
//! the "no animation pack" warning applies — no first-person clips
//! are loaded at all.

//! True when the loaded clip set is empty (Java's state check over
/// the animation manager's registry).
pub fn is_missing(first_person_clip_count: usize) -> bool {
    first_person_clip_count == 0
}

/// The warning's title lang key.
pub const TITLE_KEY: &str = "punchy.missing_pack_warning.title";
