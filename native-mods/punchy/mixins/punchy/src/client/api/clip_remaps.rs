//! Port of `punchy.client.api.ClipRemaps`: clip-name remapping —
//! before a clip is looked up, registered remaps may substitute
//! another name, either for the name as asked or for its
//! handedness-stripped base (`attack_right` → base `attack`, with
//! the suffix re-attached to the substitute).
//!
//! [`target`] iterates `kinds::CLIP_REMAPS` through `kind::call`
//! (which owns the busy/budget/drop bookkeeping), as at Java's
//! call sites. [`Entry`] / [`RuleRemap`] are the rule-file form
//! (built by `clip_rules`): gated name→name maps whose gates are
//! the sibling `gates::Gates`, shared behind a `RefCell` because
//! `Gates::holds` caches.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use crate::api::punchy_api;

use super::gates::Gates;
use super::{api_registry, conditions, kind, kinds};

thread_local! {
    static BUSY: Cell<bool> = const { Cell::new(false) };
    static HANDED: Cell<bool> = const { Cell::new(false) };
}

/// Java's `ClipRemaps.target`: the substitute name for `name`, or
/// `None` when no counting remap answers. Each registration is
/// asked first with the name as-is, then (when the name carries a
/// `_left` / `_right` suffix) with the stripped base; a base
/// answer gets the original suffix re-attached and marks
/// [`was_handed`]. Re-entrant calls answer `None`, as in Java.
pub fn target(name: &str) -> Option<String> {
    HANDED.with(|handed| handed.set(false));
    if BUSY.with(|busy| busy.get()) || kinds::CLIP_REMAPS.is_empty() {
        return None;
    }
    let built_in = api_registry::built_in_mod_support();
    let main_hand = conditions::choosing_main_hand();
    let base = handed_base(name);
    BUSY.with(|busy| busy.set(true));
    let mut answer = None;
    'outer: for reg in kinds::CLIP_REMAPS.list() {
        if !reg.counts(built_in) {
            continue;
        }
        if let Some(found) = ask(&reg, name, main_hand) {
            answer = Some(found);
            break 'outer;
        }
        if let Some(base) = &base {
            if let Some(found) = ask(&reg, base, main_hand) {
                HANDED.with(|handed| handed.set(true));
                answer = Some(format!("{}{}", found, &name[base.len()..]));
                break 'outer;
            }
        }
    }
    BUSY.with(|busy| busy.set(false));
    answer
}

/// Java's `wasHanded`: the last [`target`] answer came from a
/// handedness-stripped base.
pub fn was_handed() -> bool {
    HANDED.with(|handed| handed.get())
}

/// Java's `ask`: one registration's answer, normalized (trimmed,
/// non-empty, different from the asked name). A busy or throwing
/// registration answers nothing (`kind::call` drops a thrower).
fn ask(
    reg: &super::reg::Reg<punchy_api::ClipRemap>,
    name: &str,
    main_hand: bool,
) -> Option<String> {
    let found = kind::call(&kinds::CLIP_REMAPS, reg, |remap| remap(name, main_hand))?;
    let found = found?.trim().to_string();
    if found.is_empty() || found == name {
        None
    } else {
        Some(found)
    }
}

/// Java's `handedBase`: the name without its `_right` / `_left`
/// suffix, when a non-empty base remains.
fn handed_base(name: &str) -> Option<String> {
    for suffix in ["_right", "_left"] {
        if name.len() > suffix.len() && name.ends_with(suffix) {
            return Some(name[..name.len() - suffix.len()].to_string());
        }
    }
    None
}

/// Java's `ClipRemaps.Entry`: one rule-file remap entry — a gate
/// plus a clip name map, at a priority.
pub struct Entry {
    pub gates: Gates,
    pub clips: HashMap<String, String>,
    pub priority: i32,
}

/// Java's `ClipRemaps.RuleRemap`: the remap a compiled
/// `clip_remaps` rule registers — the first entry whose map names
/// the clip and whose gate holds answers. Entries sit behind a
/// `RefCell` because gate tests cache.
pub struct RuleRemap {
    entries: RefCell<Vec<Entry>>,
}

impl RuleRemap {
    pub fn new(entries: Vec<Entry>) -> RuleRemap {
        RuleRemap {
            entries: RefCell::new(entries),
        }
    }

    /// Java's `RuleRemap.remap(clip, mainHand)`: the main-hand
    /// flag is not read by the rule form (its gates carry the
    /// conditions), as in Java.
    pub fn remap(&self, clip: &str, _main_hand: bool) -> Option<String> {
        let mut entries = self.entries.borrow_mut();
        for entry in entries.iter_mut() {
            if let Some(found) = entry.clips.get(clip) {
                if entry.gates.holds() {
                    return Some(found.clone());
                }
            }
        }
        None
    }

    /// This remap as the public API callback a `clip_remaps`
    /// registration holds.
    pub fn into_remap(self) -> punchy_api::ClipRemap {
        let shared = Rc::new(self);
        Rc::new(move |clip, main_hand| shared.remap(clip, main_hand))
    }
}
