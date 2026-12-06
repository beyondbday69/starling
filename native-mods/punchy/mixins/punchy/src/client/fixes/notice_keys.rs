//! Port of `punchy.client.fixes.NoticeKeys`: the translation
//! keys of Punchy's notices (the one-time hints: inspect key
//! hint, pack-applied notice, conflict notices) — centralised
//! so the UI (Stage 5) and the glue agree on the keys.

/// The key of the inspect-binding hint notice.
pub const INSPECT_HINT: &str = "punchy.notice.inspect_hint";
/// The key of the "a Punchy pack was applied" notice.
pub const PACK_APPLIED: &str = "punchy.notice.pack_applied";
/// The key of the generic "settings changed" notice.
pub const SETTINGS_CHANGED: &str = "punchy.notice.settings_changed";

/// All notice keys, for the language-file audit.
pub const ALL: &[&str] = &[INSPECT_HINT, PACK_APPLIED, SETTINGS_CHANGED];
