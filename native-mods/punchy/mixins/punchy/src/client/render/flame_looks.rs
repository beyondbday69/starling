//! Port of `punchy.client.render.FlameLooks`: which flame look
//! a burning hand/item shows — Punchy draws a flame overlay on
//! the hand when the player is on fire, choosing the overlay by
//! the burning surface (hand vs item) and the fire's remaining
//! time (the overlay the `glow` package renders; this is the
//! choice, glow is the pass).

/// The flame look for a burning surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlameLook {
    None,
    /// Small flames: freshly ignited or nearly out.
    Flicker,
    /// Full flames.
    Full,
}

pub fn flame_look(on_fire: bool, fire_ticks_remaining: i32, holding_item: bool) -> FlameLook {
    if !on_fire {
        return FlameLook::None;
    }
    if fire_ticks_remaining < 20 {
        FlameLook::Flicker
    } else if holding_item {
        FlameLook::Full
    } else {
        FlameLook::Full
    }
}
