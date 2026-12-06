//! Port of `punchy.client.state.ChargedThrow`: the shared facts about
//! a charged throw (trident) — which release clip a used item throws
//! with, from its loyalty/riptide state.

use super::ItemSnapshot;

/// The release clip base name for a thrown item: riptide beats loyalty
/// beats the plain throw, as in Java's throw-clip choice.
pub fn throw_clip_base(item: &ItemSnapshot) -> &'static str {
    if item.has_riptide {
        "use_trident_throw_riptide"
    } else if item.has_loyalty {
        "use_trident_throw_loyalty"
    } else {
        "use_trident_throw"
    }
}

/// The wind-up clip base name for a throw use.
pub fn windup_clip_base(_item: &ItemSnapshot) -> &'static str {
    "use_trident"
}

/// Minimum use ticks before a release counts as a charged throw
/// (vanilla trident needs 10 ticks to throw).
pub const MIN_CHARGE_TICKS: i32 = 10;

/// True when a use of `use_ticks` ticks can release as a throw.
pub fn is_charged(use_ticks: i32) -> bool {
    use_ticks >= MIN_CHARGE_TICKS
}
