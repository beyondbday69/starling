//! Port of `punchy.client.api.EquipFacts`: the data-comparison
//! questions the equip rules ask about two stacks — do they differ
//! in any of a list of components, and are they the same except
//! for a list of components.
//!
//! Java's `Object` stacks become the port's `ItemSnapshot` (see
//! `client::state::snapshot`), and the component/nbt name lists
//! stay `String` lists. Java's reflective `Loader` (which loads
//! `McEquipFacts` by name and caches it) becomes module state:
//! `get()` returns the replacement set with `set()`, or the
//! built-in `McEquipFacts` adapter; a load failure in Java left
//! `facts` null, here the adapter is compiled in, so `get()`
//! always succeeds — the one divergence, noted in the doc.

use std::cell::RefCell;
use std::rc::Rc;

use crate::client::state::snapshot::ItemSnapshot;

use super::mc_equip_facts::McEquipFacts;

/// Java's `EquipFacts` interface.
pub trait EquipFacts {
    /// Java's `differs`: true when any named component's value
    /// differs between `a` and `b`. An empty component list (or a
    /// pair the implementation cannot read) reads false.
    fn differs(
        &self,
        a: &ItemSnapshot,
        b: &ItemSnapshot,
        components: &[String],
        nbt: &[String],
    ) -> bool;

    /// Java's `sameExcept`: true when the two stacks agree on
    /// every component except the named ones (and the ones Punchy
    /// itself always ignores).
    fn same_except(
        &self,
        a: &ItemSnapshot,
        b: &ItemSnapshot,
        components: &[String],
        nbt: &[String],
    ) -> bool;
}

// The replacement installed by `set` (Java's `Loader.replace`),
// plus the lazily built built-in adapter. Thread-local: the facts
// are `Rc` trait objects and every caller runs on the game thread
// (the crate's usual pattern for shared state).
thread_local! {
    static REPLACEMENT: RefCell<Option<Rc<dyn EquipFacts>>> = const { RefCell::new(None) };
    static BUILTIN: RefCell<Option<Rc<dyn EquipFacts>>> = const { RefCell::new(None) };
}

/// Java's `EquipFacts.get()` / `Loader.facts()`: the installed
/// replacement, or the built-in Minecraft adapter. Java's
/// loader can fail and leave the facts null; the port's
/// adapter is compiled in, so this always returns `Some` —
/// the `Option` shape is kept for the callers that mirror
/// Java's null check.
pub fn get() -> Option<Rc<dyn EquipFacts>> {
    if let Some(facts) = REPLACEMENT.with(|slot| slot.borrow().clone()) {
        return Some(facts);
    }
    Some(BUILTIN.with(|slot| {
        slot.borrow_mut()
            .get_or_insert_with(|| Rc::new(McEquipFacts::new()) as Rc<dyn EquipFacts>)
            .clone()
    }))
}

/// Java's `EquipFacts.set()` / `Loader.replace`: install a
/// replacement (used by tests and by mods that bring their own
/// stack model).
pub fn set(facts: Rc<dyn EquipFacts>) {
    REPLACEMENT.with(|slot| *slot.borrow_mut() = Some(facts));
}
