//! Port of `punchy.client.api.StackFacts`: the stack facts the
//! stack selectors (`StackKeys`) read, behind an interface the
//! Minecraft-backed implementation (`mc_stack_facts`, the facts
//! group) fills in.
//!
//! Divergences: Java's methods take the live `ItemStack` as an
//! `Object`; the port's stacks are `ItemSnapshot`s, and the facts
//! implementation resolves the component/NBT detail a snapshot does
//! not carry from the host item the snapshot was taken from (the
//! same seam the snapshot itself documents). Java's reflective
//! `Loader` becomes explicit registration through [`set`], exactly
//! as in `player_facts`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::client::state::snapshot::ItemSnapshot;

use super::mc_stack_facts::McStackFacts;

/// Java's `StackFacts`: component/NBT-era reads over one stack.
pub trait StackFacts {
    /// This Minecraft version stores stack data as components
    /// (Java's `usesComponents`).
    fn uses_components(&self) -> bool;
    /// This Minecraft version stores stack data as NBT (Java's
    /// `usesNbt`).
    fn uses_nbt(&self) -> bool;
    /// The stack carries the named component (a full
    /// `namespace:path` id; callers default the namespace).
    fn has_component(&self, stack: &ItemSnapshot, component: &str) -> bool;
    /// The stack's NBT carries the named key.
    fn has_nbt_key(&self, stack: &ItemSnapshot, key: &str) -> bool;
    /// The stack's custom name, if it has one.
    fn custom_name(&self, stack: &ItemSnapshot) -> Option<String>;
    /// The stack's custom model data, or NaN when it has none.
    fn custom_model_data(&self, stack: &ItemSnapshot) -> f64;
    /// The stack carries the named enchantment (a full
    /// `namespace:path` id; callers default the namespace).
    fn has_enchantment(&self, stack: &ItemSnapshot, enchantment: &str) -> bool;
    /// The stack is damaged (durability below max).
    fn damaged(&self, stack: &ItemSnapshot) -> bool;
    /// The stack's remaining durability as a 0..1 fraction (1 when
    /// undamageable).
    fn durability(&self, stack: &ItemSnapshot) -> f64;
}

thread_local! {
    /// The registered replacement (thread-local: the facts are an
    /// `Rc` trait object and every caller runs on the game thread).
    static STATE: RefCell<Option<Rc<dyn StackFacts>>> = const { RefCell::new(None) };
}

/// Java's `StackFacts.get`: the registered replacement, or the
/// built-in Minecraft adapter (Java's reflective default).
pub fn get() -> Rc<dyn StackFacts> {
    if let Some(facts) = STATE.with(|slot| slot.borrow().clone()) {
        return facts;
    }
    Rc::new(McStackFacts::new())
}

/// Java's `StackFacts.set`: replace the facts implementation.
pub fn set(replacement: Option<Rc<dyn StackFacts>>) {
    STATE.with(|slot| *slot.borrow_mut() = replacement);
}
