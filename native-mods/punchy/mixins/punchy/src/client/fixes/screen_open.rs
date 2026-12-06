//! Port of `punchy.client.fixes.ScreenOpen`: whether a screen
//! is open that pauses hand animation — Punchy's engine freezes
//! hand-in/hand-out while a container screen is up (the hand is
//! not rendered anyway) and the inspect key is ignored there.
//! The glue maps the host's screen enum onto these names.

/// Screen names that count as "a screen is open" for the hand
/// pass: anything but the in-game HUD (the host reports the
/// playing screen as its no-screen state).
pub fn screen_blocks_hands(screen_name: &str) -> bool {
    !matches!(screen_name, "" | "hud" | "playing" | "none")
}
