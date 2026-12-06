//! Port of `punchy.client.state.ThrowUse`: the shared test for "this
//! use is a throw wind-up" (trident-style) versus a real spear's kinetic
//! charge. The per-item predicates live on `ItemSnapshot` (they are
//! stack reads); this module carries the use-level decision the
//! trident/spear machines share.

use super::{ItemSnapshot, PlayerSnapshot};

/// Java's `ThrowUse.tridentAnimation(ItemStack)`.
pub fn trident_animation(item: &ItemSnapshot) -> bool {
    item.trident_animation()
}

/// Java's `ThrowUse.realSpear(ItemStack)`.
pub fn real_spear(item: &ItemSnapshot) -> bool {
    item.is_spear()
}

/// True when the snapshot's current use is a throw wind-up: the used
/// item has the trident throw animation and is not a real spear.
pub fn is_throw_use(snap: &PlayerSnapshot) -> bool {
    snap.using_item && trident_animation(snap.use_item()) && !real_spear(snap.use_item())
}

/// True when the snapshot's current use is a real spear's kinetic
/// charge (the spear machine's domain, not the trident machine's).
pub fn is_spear_charge(snap: &PlayerSnapshot) -> bool {
    snap.using_item && real_spear(snap.use_item()) && snap.use_item().use_animation == "spear"
}
