//! Port of `punchy.client.state.ApiEntries`: the named clip entries
//! the Punchy API (Stage 7) exposes to other mods — the well-known
//! type keys and their alias lists, re-exported from the manager's
//! type table so API consumers and the engine can never disagree.
//! The API surface itself is Stage 7; this module is its data.

use crate::client::animation::punchy_animation_manager::type_clip_aliases;

/// The well-known entry (type) names, in the order Java's API lists
/// them.
pub const ENTRY_NAMES: &[&str] = &[
    "attack",
    "mining",
    "useItem",
    "interaction",
    "spearCharge",
    "inspect",
    "handIn",
    "handOut",
    "falling",
    "triggerable",
    "useShield",
    "useBow",
    "useBowShot",
    "useCrossbow",
    "useCrossbowShot",
    "useTrident",
    "useTridentThrow",
    "useEat",
    "useDrink",
    "idle",
];

/// The clip aliases an entry resolves through (empty for unknown
/// entries).
pub fn entry_aliases(entry_name: &str) -> &'static [&'static str] {
    type_clip_aliases(entry_name)
}

/// True when `entry_name` is a well-known API entry.
pub fn is_entry(entry_name: &str) -> bool {
    ENTRY_NAMES.contains(&entry_name)
}
