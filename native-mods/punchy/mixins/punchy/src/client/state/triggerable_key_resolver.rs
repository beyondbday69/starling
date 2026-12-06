//! Port of `punchy.client.state.TriggerableKeyResolver`: maps a
//! triggerable key's name to the clip/type it should play. In Java the
//! mapping comes from the triggerable keybind definitions and the
//! tuning entries; here the snapshot's triggerable event already
//! carries the key's clip/type name (the glue resolves the physical
//! key through the same definitions), and this resolver normalizes it
//! to a type key for the resolver chain.

use crate::client::animation::punchy_animation_manager::normalize_type_key;

/// The type key a triggerable event name resolves to. Names are clip or
/// type names as authored in the keybind definitions; both normalize
/// the same way the type table does.
pub fn resolve_type_key(event_name: &str) -> String {
    normalize_type_key(event_name)
}

/// True when a triggerable event name is usable at all (non-blank).
pub fn is_resolvable(event_name: &str) -> bool {
    !event_name.trim().is_empty()
}
