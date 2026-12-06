//! Port of `punchy.client.api.ItemRigTypes`: the animation
//! types model-parts items declare in their tuning entries —
//! `on:<moment>` types that play when a moment fires for the
//! hand, and `while:<condition>` types that persist while a
//! condition holds (optionally restricted with `@main` /
//! `@off` / `@any`).
//!
//! Java resolves an item's definition reflectively through
//! `BedrockItemSystem.resolveDefinition` and caches the parsed
//! types per definition object; a reflection failure disables
//! the feature with one warning. The port takes the
//! definition's type strings as input (the bedrock-items group
//! owns resolving them, from the same tuning entries Java
//! reads) and caches by the stack's item id — the snapshot
//! carries no definition object identity. The parse itself
//! (prefixes, hand suffixes, `Moments::name_of` normalization
//! of the `on:` name) is Java's exactly, including its quirk:
//! an `on:` entry stores the *original* type string as the
//! type to play and only its moment name is normalized, while
//! a `while:` entry stores the original string as its type
//! and the suffix-stripped remainder as its condition.
//!
//! The per-tick application goes through `RigBridge`, the
//! slice of `McEngineBridge` / `ItemAnimationManager` this
//! class calls; conditions evaluate through the caller's
//! `condition` closure (Java's `PunchyApi.conditionValue`
//! under `Hooks.choosing` for the hand's stack — the caller
//! sets that context up, as the choosing state is the hooks
//! group's).

use std::cell::RefCell;
use std::collections::HashMap;

use crate::client::state::snapshot::{Hand, ItemSnapshot, PlayerSnapshot};

use super::moments;

/// Java's `ItemRigTypes.While`: one parsed `while:` entry.
#[derive(Clone, Debug, PartialEq)]
pub struct While {
    /// The full original type string (what gets set as the
    /// persistent type), as in Java.
    pub type_name: String,
    /// The condition text (suffix stripped).
    pub condition: String,
    /// 0 = any hand, 1 = main, 2 = off.
    pub hand: i32,
}

/// Java's `ItemRigTypes.Types`: one definition's parsed types.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Types {
    /// `(moment name, type to play)` pairs from `on:` entries.
    pub on: Vec<(String, String)>,
    pub whiles: Vec<While>,
}

impl Types {
    pub fn is_empty(&self) -> bool {
        self.on.is_empty() && self.whiles.is_empty()
    }
}

/// Java's `read(definition)`: parse a definition's
/// model-parts animation type strings. Entries that are not
/// strings with a type are the caller's filter (Java checks
/// the entry type); here the input is already the type
/// strings, in order.
pub fn read_types(type_strings: &[String]) -> Types {
    let mut types = Types::default();
    for raw in type_strings {
        let s = raw.trim();
        let lower = s.to_ascii_lowercase();
        if lower.starts_with("on:") && lower.len() > "on:".len() {
            types
                .on
                .push((moments::name_of(&lower["on:".len()..]), s.to_string()));
        } else if lower.starts_with("while:") && lower.len() > "while:".len() {
            let mut condition = s["while:".len()..].trim().to_string();
            let condition_lower = condition.to_ascii_lowercase();
            let mut hand = 0;
            if condition_lower.ends_with("@main") {
                hand = 1;
                condition.truncate(condition.len() - "@main".len());
            } else if condition_lower.ends_with("@off") {
                hand = 2;
                condition.truncate(condition.len() - "@off".len());
            } else if condition_lower.ends_with("@any") {
                condition.truncate(condition.len() - "@any".len());
            }
            if !condition.is_empty() {
                types.whiles.push(While {
                    type_name: s.to_string(),
                    condition,
                    hand,
                });
            }
        }
    }
    types
}

/// The engine surface `ItemRigTypes` drives (Java's
/// `McEngineBridge` + `ItemAnimationManager` persistent types).
pub trait RigBridge {
    /// Java's `bridge.itemRig(mainHand, type, false)`: play a
    /// rig type for a moment.
    fn item_rig(&mut self, main_hand: bool, type_name: &str);
    /// Java's `bridge.persistentTypeOf(hand)`.
    fn persistent_type_of(&self, hand: Hand) -> Option<String>;
    /// Java's `ItemAnimationManager.setPersistentType`.
    fn set_persistent_type(&mut self, hand: Hand, type_name: &str);
    /// Java's `ItemAnimationManager.clearPersistentType`.
    fn clear_persistent_type(&mut self, hand: Hand, type_name: &str);
}

#[derive(Default)]
struct State {
    /// Parsed types by item id (Java's per-definition cache).
    by_item: HashMap<String, Types>,
    /// The persistent type this class set, per hand (Java's
    /// `ACTIVE`).
    active: HashMap<Hand, String>,
    held_has_types: bool,
    broken: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Java's `heldHasTypes()`: either held item currently has
/// rig types (the moment handler's fast gate).
pub fn held_has_types() -> bool {
    STATE.with(|state| state.borrow().held_has_types)
}

/// Feed a definition's type strings for an item id (the
/// bedrock-items group's resolution step); replaces any cached
/// parse. An item with no entry has no types.
pub fn provide_types(item_id: &str, type_strings: &[String]) {
    let types = read_types(type_strings);
    STATE.with(|state| {
        state
            .borrow_mut()
            .by_item
            .insert(item_id.to_string(), types);
    });
}

/// Mark the resolver broken (Java's reflective failure latch):
/// `tick` then reports no types until `forget`.
pub fn mark_broken() {
    STATE.with(|state| state.borrow_mut().broken = true);
}

fn types_of(stack: &ItemSnapshot) -> Option<Types> {
    if stack.is_empty() {
        return None;
    }
    STATE.with(|state| {
        let state = state.borrow();
        if state.broken {
            return None;
        }
        state
            .by_item
            .get(&stack.id)
            .filter(|types| !types.is_empty())
            .cloned()
    })
}

/// Java's `onMoment(bridge, name, momentHand)`: play the `on:`
/// types of the held items whose moment this is.
pub fn on_moment(
    bridge: &mut dyn RigBridge,
    name: &str,
    moment_hand: i32,
    player: &PlayerSnapshot,
) {
    if !held_has_types() || !player.in_world {
        return;
    }
    for hand in [Hand::Main, Hand::Off] {
        let hand_number = if hand == Hand::Main { 1 } else { 2 };
        if moment_hand != 0 && moment_hand != hand_number {
            continue;
        }
        if let Some(types) = types_of(player.item_in_hand(hand)) {
            for (moment, type_name) in &types.on {
                if moment == name {
                    bridge.item_rig(hand == Hand::Main, type_name);
                }
            }
        }
    }
}

/// Java's `tick(bridge)`: maintain the `while:` persistent
/// types for both hands and refresh `held_has_types`.
/// `condition` evaluates a condition for a hand's stack (the
/// caller provides the choosing context, per the module doc).
pub fn tick(
    bridge: &mut dyn RigBridge,
    player: &PlayerSnapshot,
    condition: &dyn Fn(&str, &ItemSnapshot, bool) -> bool,
) {
    if !player.in_world || STATE.with(|state| state.borrow().broken) {
        STATE.with(|state| state.borrow_mut().held_has_types = false);
        return;
    }
    let mut any_types = false;
    for hand in [Hand::Main, Hand::Off] {
        let stack = player.item_in_hand(hand);
        let types = types_of(stack);
        if types.is_some() {
            any_types = true;
        }
        let hand_number = if hand == Hand::Main { 1 } else { 2 };
        let mut chosen: Option<String> = None;
        if let Some(types) = &types {
            for entry in &types.whiles {
                if (entry.hand == 0 || entry.hand == hand_number)
                    && condition(&entry.condition, stack, hand == Hand::Main)
                {
                    chosen = Some(entry.type_name.clone());
                    break;
                }
            }
        }
        let active = STATE.with(|state| state.borrow().active.get(&hand).cloned());
        let mut active = active;
        if let Some(current) = &active {
            if Some(current) != chosen.as_ref() {
                if bridge.persistent_type_of(hand).as_deref() == Some(current.as_str()) {
                    bridge.clear_persistent_type(hand, current);
                }
                STATE.with(|state| {
                    state.borrow_mut().active.remove(&hand);
                });
                active = None;
            }
        }
        if let Some(chosen) = chosen {
            if active.is_none() && bridge.persistent_type_of(hand).is_none() {
                bridge.set_persistent_type(hand, &chosen);
                STATE.with(|state| {
                    state.borrow_mut().active.insert(hand, chosen);
                });
            }
        }
    }
    STATE.with(|state| state.borrow_mut().held_has_types = any_types);
}

/// Java's `forget()`: clear every persistent type this class
/// set, the parse cache, and the broken latch's effect on
/// `heldHasTypes` (Java clears the definition cache too).
pub fn forget(bridge: &mut dyn RigBridge) {
    let actives: Vec<(Hand, String)> = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let actives: Vec<(Hand, String)> = state.active.drain().collect();
        state.by_item.clear();
        state.held_has_types = false;
        actives
    });
    for (hand, type_name) in actives {
        bridge.clear_persistent_type(hand, &type_name);
    }
}
