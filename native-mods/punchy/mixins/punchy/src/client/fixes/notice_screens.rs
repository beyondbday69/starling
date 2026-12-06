//! Port of `punchy.client.fixes.NoticeScreens`: which screens
//! may show Punchy notices — notices appear on the title and
//! pause screens and in game, never over a container or the
//! loading screen (Java's rule, so a notice can't fight a
//! screen the player is working in).

/// Whether a notice may be shown over the named screen.
pub fn notice_allowed(screen_name: &str) -> bool {
    matches!(
        screen_name,
        "" | "hud" | "playing" | "none" | "title" | "pause"
    )
}
