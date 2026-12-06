//! Port of `punchy.client.api.Gates`: a cached condition gate for
//! a rules entry — the entry's `when` condition, re-tested at most
//! every 50 ms of wall time and never twice within one conditions
//! epoch — plus the `requiresMods` presence test.
//!
//! Java's JSON types (`JsonObject`/`JsonElement`) are
//! `serde_json::Value` here. The condition itself is the sibling
//! [`conditions`](super::conditions) module's `Cond`.

use serde_json::Value;

use std::cell::RefCell;
use std::rc::Rc;

use super::budget;
use super::conditions::{self, Cond, Facts};
use super::known_mods;
use super::selector::Selector;

/// Java's `Gates.KEEP_NANOS`: how long a tested answer is kept.
const KEEP_NANOS: i64 = 50_000_000;

/// A cached condition gate (Java's `Gates`). `cond: None` is
/// Java's shared `Gates.NONE`, which always holds.
#[derive(Clone, Debug)]
pub struct Gates {
    cond: Option<Cond>,
    // The 50 ms answer cache lives in cells: rule entries hold their
    // gate behind shared references (registry values, `Rc`s), exactly
    // as Java's mutable fields sat behind object references, so
    // `holds` is a `&self` test.
    at: std::cell::Cell<i64>,
    value: std::cell::Cell<bool>,
    known: std::cell::Cell<bool>,
    epoch: std::cell::Cell<i32>,
}

impl Gates {
    /// Java's `Gates.NONE`.
    pub fn none() -> Self {
        Self {
            cond: None,
            at: std::cell::Cell::new(0),
            value: std::cell::Cell::new(false),
            known: std::cell::Cell::new(false),
            epoch: std::cell::Cell::new(0),
        }
    }

    /// Java's `Gates.of(entry, source)`: build the gate for a rules
    /// entry, or the always-holding gate when the entry carries no
    /// condition.
    pub fn of(entry: &serde_json::Map<String, Value>, source: &str) -> Gates {
        match conditions::gate(entry, source) {
            None => Gates::none(),
            Some(cond) => Gates {
                cond: Some(cond),
                at: std::cell::Cell::new(0),
                value: std::cell::Cell::new(false),
                known: std::cell::Cell::new(false),
                epoch: std::cell::Cell::new(0),
            },
        }
    }

    /// Java's `Gates.modsPresent`: every named mod is loaded. Each
    /// name is tried lower-cased and as written, as Java does.
    pub fn mods_present(requires_mods: Option<&Value>) -> bool {
        for name in Selector::strings(requires_mods) {
            let trimmed = name.trim();
            if !known_mods::loaded(&trimmed.to_lowercase()) && !known_mods::loaded(trimmed) {
                return false;
            }
        }
        true
    }

    /// Java's `isNone`.
    pub fn is_none(&self) -> bool {
        self.cond.is_none()
    }

    /// Java's `cond()`.
    pub fn cond(&self) -> Option<&Cond> {
        self.cond.as_ref()
    }

    /// Java's `holds`: the cached answer while it is fresh (under
    /// 50 ms old and in the same conditions epoch), else a fresh
    /// test. (The port's `Cond::test` takes the current facts,
    /// where Java's reads them from the game; the facts come from
    /// the installed provider — see [`set_facts_provider`] —
    /// defaulting to empty facts.)
    pub fn holds(&self) -> bool {
        let facts = facts_provider();
        self.holds_with_facts(&facts)
    }

    /// [`Gates::holds`] against caller-supplied facts.
    pub fn holds_with_facts(&self, facts: &Facts) -> bool {
        let Some(cond) = &self.cond else {
            return true;
        };
        let now = budget::nanos();
        let epoch = conditions::epoch();
        if self.known.get() && now - self.at.get() < KEEP_NANOS && epoch == self.epoch.get() {
            return self.value.get();
        }
        let value = cond.test_with(facts);
        self.value.set(value);
        self.at.set(now);
        self.epoch.set(epoch);
        self.known.set(true);
        value
    }
}

thread_local! {
    static FACTS_PROVIDER: RefCell<Option<Rc<dyn Fn() -> Facts>>> = const { RefCell::new(None) };
}

/// Install the facts provider [`Gates::holds`] tests against (the
/// glue supplies the live facts; Java's gates read them from the
/// game inside `Cond.test()`).
pub fn set_facts_provider(provider: Option<Rc<dyn Fn() -> Facts>>) {
    FACTS_PROVIDER.with(|slot| *slot.borrow_mut() = provider);
}

fn facts_provider() -> Facts {
    FACTS_PROVIDER.with(|slot| match slot.borrow().as_ref() {
        Some(provider) => provider(),
        None => Facts::default(),
    })
}
