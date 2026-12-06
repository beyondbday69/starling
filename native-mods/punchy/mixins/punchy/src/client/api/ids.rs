//! Port of `punchy.client.api.Ids`: the id arithmetic every API
//! registry shares — `punchy/` ownership, `/`-path prefix lookups
//! (a setting for `a/b` covers `a/b/c`), per-id priorities and
//! budgets, the player's off-switch set, and the set of ids the
//! loaded rules have taken over.
//!
//! Java keeps these in concurrent maps/sets read from several
//! threads; the port is game-thread only, so they live in
//! thread-locals. `priority()` re-sorts every kind, exactly as
//! Java's does.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use super::kind;
use super::reg::Reg;

/// Java's `Ids.PUNCHYS`.
pub const PUNCHYS: &str = "punchy/";

thread_local! {
    static PRIORITY: RefCell<HashMap<String, i32>> = RefCell::new(HashMap::new());
    static BUDGET: RefCell<HashMap<String, i32>> = RefCell::new(HashMap::new());
    static PLAYER_OFF: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static TAKEN_BY_RULES: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// Java's `Ids.priority(id, priority)`: set an id's (or id prefix's)
/// priority and re-sort every kind.
pub fn priority(id: &str, priority: i32) {
    PRIORITY.with(|map| {
        map.borrow_mut().insert(id.to_string(), priority);
    });
    kind::resort_all();
}

/// Java's `Ids.priority(Reg)`.
pub fn priority_of_reg<T>(reg: &Reg<T>) -> i32 {
    match own_in(0, &reg.id) {
        Some(found) => found,
        None => default_priority(&reg.id, reg.from_rules),
    }
}

/// Java's `Ids.priority(String, boolean)`.
pub fn priority_of(id: &str, from_rules: bool) -> i32 {
    match own_in(0, id) {
        Some(found) => found,
        None => default_priority(id, from_rules),
    }
}

fn default_priority(id: &str, from_rules: bool) -> i32 {
    if from_rules {
        -50
    } else if id.starts_with(PUNCHYS) {
        -100
    } else {
        0
    }
}

/// Java's `own`: the map's value for `id`, or for its nearest
/// `/`-parent, or `None`.
fn own_lookup(map: &HashMap<String, i32>, id: &str) -> Option<i32> {
    if map.is_empty() {
        return None;
    }
    let mut s = id;
    loop {
        if let Some(found) = map.get(s) {
            return Some(*found);
        }
        let Some(i) = s.rfind('/') else { return None };
        if i == 0 {
            return None;
        }
        s = &s[..i];
    }
}

fn own_in(which: u8, id: &str) -> Option<i32> {
    match which {
        0 => PRIORITY.with(|map| own_lookup(&map.borrow(), id)),
        _ => BUDGET.with(|map| own_lookup(&map.borrow(), id)),
    }
}

fn budget_in(id: &str) -> Option<i32> {
    own_in(1, id)
}

/// Java's `Ids.budget(id, micros)`.
pub fn budget(id: &str, micros: i32) {
    BUDGET.with(|map| {
        map.borrow_mut().insert(id.to_string(), micros);
    });
}

/// Java's `Ids.budgetMicros`: the id's budget, clamped to
/// `[default, default * 4]`, or the default when unset.
pub fn budget_micros(id: &str, default_micros: i32) -> i32 {
    match budget_in(id) {
        None => default_micros,
        Some(set) => default_micros.max(set.min(default_micros * 4)),
    }
}

/// Java's `Ids.playerOff(Collection)`: replace the player's
/// off-switch set (empty clears it).
pub fn player_off(ids: &[String]) {
    PLAYER_OFF.with(|set| {
        *set.borrow_mut() = ids.iter().cloned().collect();
    });
}

/// Java's `Ids.playerOff()`.
pub fn player_off_set() -> HashSet<String> {
    PLAYER_OFF.with(|set| set.borrow().clone())
}

/// Java's `Ids.takenByRules(Set)`: replace the taken-over set.
pub fn set_taken_by_rules(ids: &HashSet<String>) {
    TAKEN_BY_RULES.with(|set| {
        *set.borrow_mut() = ids.clone();
    });
}

/// Java's `Ids.takenByRules(String)`: the id or one of its parents
/// was taken over by rules.
pub fn taken_by_rules(id: &str) -> bool {
    TAKEN_BY_RULES.with(|set| {
        let set = set.borrow();
        !set.is_empty() && in_set(&set, id)
    })
}

/// Java's `Ids.counts(Reg, boolean)`.
pub fn counts_reg<T>(reg: &Reg<T>, punchys_on: bool) -> bool {
    if reg.from_rules {
        true
    } else {
        counts(&reg.id, reg.punchys, punchys_on)
    }
}

/// Java's `Ids.counts(String, boolean)`.
pub fn counts_id(id: &str, punchys_on: bool) -> bool {
    counts(id, id.starts_with(PUNCHYS), punchys_on)
}

fn counts(id: &str, punchys: bool, punchys_on: bool) -> bool {
    if punchys && !punchys_on {
        return false;
    }
    let off = player_off_set();
    if !off.is_empty() && in_set(&off, id) {
        return false;
    }
    if !punchys {
        return true;
    }
    let taken = TAKEN_BY_RULES.with(|set| set.borrow().clone());
    taken.is_empty() || !in_set(&taken, id)
}

/// Java's `inSet`: `id` or any `/`-parent of it is in the set.
fn in_set(set: &HashSet<String>, id: &str) -> bool {
    let mut s = id;
    loop {
        if set.contains(s) {
            return true;
        }
        let Some(i) = s.rfind('/') else { return false };
        if i == 0 {
            return false;
        }
        s = &s[..i];
    }
}

/// Java's `Ids.childOf`: `id` equals `parent` or lives under it
/// (`parent` followed by `/`).
pub fn child_of(id: &str, parent: &str) -> bool {
    id == parent
        || (id.len() > parent.len()
            && id.starts_with(parent)
            && id.as_bytes()[parent.len()] == b'/')
}

/// Java's `Ids.rootOf`: the part before the first `/`.
pub fn root_of(id: &str) -> &str {
    match id.find('/') {
        None => id,
        Some(i) => &id[..i],
    }
}
