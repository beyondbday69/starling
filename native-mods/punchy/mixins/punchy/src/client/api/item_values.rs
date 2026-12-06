//! Port of `punchy.client.api.ItemValues`: per-hand, per-name
//! caching of the item values conditions ask for (Java's
//! `Conditions.itemValueOf` over the `ITEM_VALUES` registry).
//!
//! Java caches one entry per (hand, name): the value is
//! recomputed only when the engine tick changed or the held
//! stack *object* changed. The port's stacks are snapshots, so
//! identity is the snapshot's content (id, count and component
//! facts) — a rebuilt-but-identical snapshot hits the cache
//! where Java would miss it; values are pure functions of the
//! stack, so the answer is the same. NaN / infinite results are
//! stored as 0, as in Java, and an empty hand (or no facts)
//! reads 0 without touching the cache.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::client::state::snapshot::{ItemSnapshot, PlayerSnapshot};

use super::kinds;
use super::moments;

#[derive(Clone, PartialEq)]
struct Entry {
    tick: i64,
    stack: ItemSnapshot,
    value: f64,
}

#[derive(Default)]
struct Caches {
    main: HashMap<String, Entry>,
    off: HashMap<String, Entry>,
}

thread_local! {
    static CACHES: RefCell<Caches> = RefCell::new(Caches::default());
}

/// Java's `ItemValues.read(name, mainHand)`: the named value
/// of the stack in the given hand of `player` (Java resolves
/// the local player through `GameFacts`). The value itself is
/// computed by `item_value_of` — the conditions group's lookup
/// over the `ITEM_VALUES` registry (Java's
/// `Conditions.itemValueOf(name, stack)`, which returns NaN
/// when no registered value answers).
pub fn read(
    name: &str,
    main_hand: bool,
    player: &PlayerSnapshot,
    item_value_of: &dyn Fn(&str, &ItemSnapshot) -> f64,
) -> f64 {
    if !player.in_world {
        return 0.0;
    }
    let stack = if main_hand {
        &player.main_hand
    } else {
        &player.off_hand
    };
    if stack.is_empty() {
        return 0.0;
    }
    let stack = stack.clone();
    let tick = moments::tick();
    CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        let map = if main_hand {
            &mut caches.main
        } else {
            &mut caches.off
        };
        if let Some(entry) = map.get(name) {
            if entry.tick == tick && entry.stack == stack {
                return entry.value;
            }
        }
        let raw = item_value_of(name, &stack);
        let value = if raw.is_nan() || raw.is_infinite() {
            0.0
        } else {
            raw
        };
        map.insert(name.to_string(), Entry { tick, stack, value });
        value
    })
}

/// The uncached registry walk behind `read`, for reference:
/// Java's `Conditions.itemValueOf` consults only the
/// `ITEM_VALUES` registrations under `name`. It lives with the
/// conditions group; this helper is provided so callers without
/// that group can pass it as `read`'s `item_value_of`. Returns
/// NaN when nothing answers, as in Java.
pub fn registry_value(name: &str, stack: &ItemSnapshot, built_in_support: bool) -> f64 {
    for reg in kinds::ITEM_VALUES.list() {
        if reg.name.as_deref() != Some(name) || !reg.counts(built_in_support) {
            continue;
        }
        if let Some(v) = super::kind::call(&kinds::ITEM_VALUES, &reg, |value| value(stack)) {
            if !v.is_nan() {
                return v;
            }
        }
    }
    f64::NAN
}

/// Java's `ItemValues.clear()`.
pub fn clear() {
    CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        caches.main.clear();
        caches.off.clear();
    });
}
