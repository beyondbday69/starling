//! Port of `punchy.client.api.HeldItemLooks`: the held-item
//! looks — registered answers to "what stack should this hand
//! be drawn as?", plus the rule-file look (`RuleLook`) built
//! from selector/gates entries.
//!
//! `apply` walks `kinds::HELD_ITEM_LOOKS` in registry order and
//! returns the first look's non-`None` answer. The answer is an
//! `ItemSnapshot`: a real stack replaces the drawn one, and the
//! empty snapshot is Java's `NO_STACK` sentinel (the public
//! API's `punchy_api::no_stack()`) — draw nothing. Java's
//! `Object` player/drawn become the tick's `PlayerSnapshot`
//! and the drawn `ItemSnapshot`. Invocation goes through
//! [`kind::call`](super::kind::call) (Java's Budget + catch-and
//! -drop).
//!
//! `Entry::answer` lazily builds its shown stack through
//! `GameFacts::new_stack` once (`made`), warning once (through
//! the clip sounds' warn-once, as in Java) when the shown id
//! names no item; a `None` `show` answers `NO_STACK`
//! immediately.

use std::rc::Rc;

use crate::api::punchy_api::{self, HeldItemLook};
use crate::client::state::snapshot::{ItemSnapshot, PlayerSnapshot};
use crate::config::punchy_config::PunchyConfig;

use super::game_facts::GameFacts;
use super::gates::Gates;
use super::kind;
use super::kinds;
use super::selector::{Look, Selector};
use super::stack_facts::StackFacts;

/// Java's `HeldItemLooks.apply(player, leftArm, drawn)`: the
/// first registered look's answer, or `None` when no look has
/// one (the caller draws the real stack).
pub fn apply(
    player: &PlayerSnapshot,
    left_arm: bool,
    drawn: &ItemSnapshot,
    config: &PunchyConfig,
) -> Option<ItemSnapshot> {
    if kinds::HELD_ITEM_LOOKS.is_empty() {
        return None;
    }
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::HELD_ITEM_LOOKS.list() {
        if !reg.counts(flag) {
            continue;
        }
        if let Some(Some(answer)) = kind::call(&kinds::HELD_ITEM_LOOKS, &reg, |look| {
            look(player, left_arm, drawn)
        }) {
            return Some(answer);
        }
    }
    None
}

/// Java's `HeldItemLooks.Entry`: one rule entry — when the
/// selector matches the drawn stack and the gates hold, the
/// entry answers with its shown stack.
pub struct Entry {
    pub selector: Selector,
    pub gates: Gates,
    /// The item id to show, or `None` to hide the held item
    /// (Java's null `show` → `NO_STACK`).
    pub show: Option<String>,
    stack: Option<ItemSnapshot>,
    made: bool,
}

impl Entry {
    pub fn new(selector: Selector, gates: Gates, show: Option<String>) -> Self {
        Self {
            selector,
            gates,
            show,
            stack: None,
            made: false,
        }
    }

    /// Java's `Entry.answer()`: the shown stack, built once;
    /// `NO_STACK` when the entry hides, `None` when the shown
    /// id names no item (after the one-time warning).
    pub fn answer(&mut self, facts: &dyn GameFacts) -> Option<ItemSnapshot> {
        let Some(show) = self.show.clone() else {
            return Some(punchy_api::no_stack());
        };
        if !self.made {
            self.stack = facts.new_stack(&show);
            if self.stack.is_none() {
                super::mc_clip_sounds::warn_once(
                    &format!("item_display:{show}"),
                    &format!("item_display shows {show}, which is not an item, so it was skipped"),
                );
            }
            self.made = true;
        }
        self.stack.clone()
    }
}

/// Java's `HeldItemLooks.RuleLook`: a `HeldItemLook` backed by
/// rule entries — the first entry whose selector matches the
/// drawn stack and whose gates hold answers. The entries are
/// behind a `RefCell` because `Entry::answer` memoizes and
/// `Gates::holds` caches.
pub struct RuleLook {
    entries: std::cell::RefCell<Vec<Entry>>,
    facts: Rc<dyn GameFacts>,
}

impl RuleLook {
    pub fn new(entries: Vec<Entry>, facts: Rc<dyn GameFacts>) -> Self {
        Self {
            entries: std::cell::RefCell::new(entries),
            facts,
        }
    }

    /// Java's `RuleLook.stack(player, leftArm, drawn)`. The
    /// selector's `Look` and the stack facts are the caller's
    /// (Java builds the look from the live stack; the port's
    /// `Look::of` does the same from a snapshot).
    pub fn stack(
        &self,
        drawn: &ItemSnapshot,
        look: &mut Look,
        stack_facts: &dyn StackFacts,
    ) -> Option<ItemSnapshot> {
        let mut entries = self.entries.borrow_mut();
        for entry in entries.iter_mut() {
            if entry.selector.matches_with(drawn, look, stack_facts) && entry.gates.holds() {
                if let Some(answer) = entry.answer(&*self.facts) {
                    return Some(answer);
                }
            }
        }
        None
    }

    /// This rule look as a registerable `HeldItemLook`, with
    /// the stack facts its selectors test against. The look is
    /// built per call from the drawn stack's id alone (no
    /// class/tag data — the glue's richer look is available by
    /// calling `stack` directly).
    pub fn into_look(self, stack_facts: Rc<dyn StackFacts>) -> HeldItemLook {
        let shared = Rc::new(self);
        Rc::new(move |_player, _left_arm, drawn| {
            let mut look = Look::of(drawn, Default::default(), Default::default());
            shared.stack(drawn, &mut look, &*stack_facts)
        })
    }
}
