//! Port of `punchy.client.menu.punchy.MovesApi`: the moves
//! (keyframe locomotion) API the menu exposes — the clip families
//! the Custom page lists.

/// The locomotion clip families, in Java's order.
pub const MOVE_FAMILIES: [&str; 6] = [
    "punchy_moves_idle",
    "punchy_moves_walk",
    "punchy_moves_sprint",
    "punchy_moves_sneak",
    "punchy_moves_swim",
    "punchy_moves_fly",
];
