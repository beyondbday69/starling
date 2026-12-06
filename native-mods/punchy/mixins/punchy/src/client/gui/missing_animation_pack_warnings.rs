//! Port of `punchy.client.gui.MissingAnimationPackWarnings`: the
//! warning lines shown when no animation pack is present.

use super::missing_animation_pack_state::TITLE_KEY;

/// The warning screen's model: title key + body keys.
pub fn warning_lines() -> Vec<&'static str> {
    vec![TITLE_KEY, "punchy.compatibility_warning.missing_pack"]
}
