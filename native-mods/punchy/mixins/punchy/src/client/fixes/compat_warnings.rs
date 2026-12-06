//! Port of `punchy.client.fixes.CompatWarnings`: the warning
//! lines for the conflicts `CompatScan` finds — the translation
//! keys the UI shows (no hardcoded strings; the keys resolve
//! through the host's language files, Stage 5's menu lists
//! them).

use super::compat_scan::CompatConflict;

/// The translation key warning about a conflict.
pub fn warning_key(conflict: CompatConflict) -> &'static str {
    match conflict {
        CompatConflict::FirstPersonModel => "punchy.compat.firstperson",
        CompatConflict::HandAnimations => "punchy.compat.hand_animations",
    }
}
