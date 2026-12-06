//! Port of `punchy.client.api.SelectorGroups`: the tuning
//! loader's group matches — parse a group's `match` object into a
//! `Selector` (without stack keys), order group selectors by
//! specificity, and test one against a stack.
//!
//! Divergence: Java's `parse` asks `Gates.modsPresent` whether the
//! match's `requires_mods` are all loaded; the port takes that
//! answer as the `mods_present` seam parameter (the caller checks
//! the raw `requires_mods` element through the known-mods table),
//! keeping this module free of the mod list.

use serde_json::Value;

use crate::client::state::snapshot::ItemSnapshot;

use super::selector::{Look, Selector};
use super::stack_facts::StackFacts;

/// Java's `SelectorGroups.parse`: the group's selector, or `None`
/// when the match is not an object, its required mods are absent,
/// or it names no item, tag or class.
pub fn parse(key: &str, mat: Option<&Value>, mods_present: bool) -> Option<Selector> {
    let Some(Value::Object(_)) = mat else {
        log::warn!(
            "Punchy: the match of the group {key} is not an object, so the group was skipped"
        );
        return None;
    };
    if !mods_present {
        return None;
    }
    let selector = Selector::of_flagged(mat, false);
    if selector.is_none() {
        log::warn!(
            "Punchy: the match of the group {key} names no item, tag or class, \
             so the group was skipped"
        );
    }
    selector
}

/// Java's `SelectorGroups.order`: the indices of `keys` /
/// `selectors` sorted by the selector's specificity, ties broken
/// by the key, case-insensitively.
pub fn order(keys: &[String], selectors: &[Selector]) -> Vec<usize> {
    let mut indices: Vec<usize> = (0..keys.len()).collect();
    indices.sort_by(|&a, &b| {
        selectors[a]
            .specificity()
            .cmp(&selectors[b].specificity())
            .then_with(|| keys[a].to_lowercase().cmp(&keys[b].to_lowercase()))
    });
    indices
}

/// Java's `SelectorGroups.matches`: false unless `selector` is a
/// `Selector` that matches the stack.
pub fn matches(
    selector: Option<&Selector>,
    stack: &ItemSnapshot,
    look: &mut Look,
    facts: &dyn StackFacts,
) -> bool {
    match selector {
        Some(selector) => selector.matches_with(stack, look, facts),
        None => false,
    }
}
