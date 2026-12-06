//! Port of `punchy.client.menu.core.showcase.ClipRate`: the
//! preview's playback-rate choices.

//! The rate options (ids + multipliers).
pub const RATES: [(&str, f32); 4] = [("0.25", 0.25), ("0.5", 0.5), ("1", 1.0), ("2", 2.0)];

/// The multiplier for a rate id (1.0 for unknown ids).
pub fn multiplier(id: &str) -> f32 {
    RATES
        .iter()
        .find(|(name, _)| *name == id)
        .map(|(_, m)| *m)
        .unwrap_or(1.0)
}
