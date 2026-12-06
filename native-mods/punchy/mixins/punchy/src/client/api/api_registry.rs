//! Port of `punchy.client.api.ApiRegistry`: the registry's front
//! door — the named registration functions other code calls, the
//! `punchy/` id refusal, the `remove` fan-out, and the shared
//! "any registration says yes" queries the engine asks.
//!
//! Divergences from Java:
//! - Java reads the Built-in Mod Support setting reflectively off
//!   `PunchyConfig`'s data object (and counts it as on when the
//!   read fails). There is no reflection here: the port reads the
//!   same field directly from `crate::current_config()` —
//!   `built_in_mod_support` unset counts as on, exactly Java's
//!   null case.
//! - Java loads `McGameFacts` reflectively for `facts()`. The
//!   port's game facts are host data; what this module needs from
//!   them is only "a local player exists", an installable hook
//!   ([`set_local_player_hook`], unset = no player). Java's
//!   identity check `player != facts.localPlayer()` has no
//!   counterpart: the port's snapshots are the local player's by
//!   construction.
//! - Java's `Object` parameters (player, stack) are the port's
//!   snapshot types, per the port's type contract.
//! - Callback failures are caught with `catch_unwind` (through
//!   [`kind::call`]) instead of Java's
//!   `catch (RuntimeException | LinkageError)`, with the same
//!   outcome: the registration is dropped and the query continues.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use crate::api::punchy_api::{AnimationFilter, FlameLook, Flames, HandCondition};
use crate::client::state::snapshot::{ItemSnapshot, PlayerSnapshot};

use super::arm_looks;
use super::conditions;
use super::diagnostics;
use super::engine;
use super::ids;
use super::kind::{self, Kind};
use super::kinds::{self, BooleanSupplier, ItemPredicate};
use super::known_mods;
use super::rule_files;

thread_local! {
    static TAKEN_AWAY: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static REFUSED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static KNOWN_MODS_ADDED: Cell<bool> = const { Cell::new(false) };
    static PUNCHYS_REGISTERING: Cell<bool> = const { Cell::new(false) };
    static LOCAL_PLAYER_HOOK: RefCell<Option<Rc<dyn Fn() -> bool>>> = const { RefCell::new(None) };
}

/// Install the "a local player exists" hook (the part of Java's
/// `GameFacts` this module reads).
pub fn set_local_player_hook(hook: Option<Rc<dyn Fn() -> bool>>) {
    LOCAL_PLAYER_HOOK.with(|slot| *slot.borrow_mut() = hook);
}

/// Whether the facts hook reports a local player.
pub fn local_player_present() -> bool {
    LOCAL_PLAYER_HOOK.with(|slot| slot.borrow().as_ref().is_some_and(|hook| hook()))
}

/// Java's `useMinecraftHands`.
pub fn use_minecraft_hands(mod_id: &str, when: BooleanSupplier) {
    add(&kinds::MINECRAFT_HANDS, mod_id, when);
}

/// Java's `disable`.
pub fn disable(mod_id: &str, when: BooleanSupplier) {
    add(&kinds::DISABLE, mod_id, when);
}

/// Java's `leaveItemsToMinecraft` (a successful add clears the
/// rule files' cache, as Java's does).
pub fn leave_items_to_minecraft(mod_id: &str, items: ItemPredicate) {
    if add(&kinds::ITEMS, mod_id, items) {
        rule_files::clear_cache();
    }
}

/// Java's `leaveBothHandsToMinecraft`.
pub fn leave_both_hands_to_minecraft(mod_id: &str, items: ItemPredicate) {
    if add(&kinds::BOTH_HANDS_ITEMS, mod_id, items) {
        rule_files::clear_cache();
    }
}

/// Java's `leaveHandsToMinecraft`.
pub fn leave_hands_to_minecraft(mod_id: &str, when: HandCondition) {
    add(&kinds::HANDS, mod_id, when);
}

/// Java's `hideArms`.
pub fn hide_arms(mod_id: &str, when: BooleanSupplier) {
    add(&kinds::HIDE_ARMS, mod_id, when);
}

/// Java's `hideArmorOnArms`.
pub fn hide_armor_on_arms(mod_id: &str, when: BooleanSupplier) {
    add(&kinds::HIDE_ARMOR, mod_id, when);
}

/// Java's `flames`.
pub fn flames(mod_id: &str, look: FlameLook) {
    add(&kinds::FLAMES, mod_id, look);
}

/// Java's `filterAnimations`.
pub fn filter_animations(mod_id: &str, filter: AnimationFilter) {
    add(&kinds::ANIMATIONS, mod_id, filter);
}

/// Java's `ApiRegistry.add`: register under an id, unless the id
/// is refused. Returns whether the registration happened.
pub fn add<T>(kind: &Kind<T>, id: &str, value: T) -> bool {
    if !accepted(id) {
        return false;
    }
    kind.put(id, value);
    true
}

/// Java's `ApiRegistry.remove`: remove a mod's registrations
/// everywhere, and tell the conditions, rule files, engine and
/// diagnostics modules the id went away.
pub fn remove(mod_id: &str) {
    kinds::init();
    kind::remove_everywhere(mod_id);
    conditions::removed(mod_id);
    rule_files::removed_from_code(mod_id);
    engine::removed(mod_id);
    diagnostics::removed(mod_id);
    rule_files::clear_cache();
    if !KNOWN_MODS_ADDED.with(|added| added.get()) {
        TAKEN_AWAY.with(|taken| {
            taken.borrow_mut().insert(mod_id.to_string());
        });
    }
}

/// Java's `accepted`: ids starting with `punchy/` are Punchy's
/// own; only Punchy's own registration pass (known mods) may use
/// them. A refusal is logged once per id.
pub fn accepted(mod_id: &str) -> bool {
    if mod_id.starts_with("punchy/") && !PUNCHYS_REGISTERING.with(|flag| flag.get()) {
        let first = TAKEN_AWAY
            .with(|_| REFUSED.with(|refused| refused.borrow_mut().insert(mod_id.to_string())));
        if first {
            log::warn!(
                "Punchy API: refused a registration under {mod_id}: ids starting with punchy/ are Punchy's own"
            );
        }
        return false;
    }
    true
}

/// Java's `ApiRegistry.counts`: whether an id's registrations
/// currently count, under the Built-in Mod Support setting.
pub fn counts(id: &str) -> bool {
    ids::counts_id(id, built_in_mod_support())
}

/// Java's `takenAway`: the id was removed before the known mods
/// were registered, so built-in support must not re-add it.
pub fn taken_away(mod_id: &str) -> bool {
    TAKEN_AWAY.with(|taken| taken.borrow().contains(mod_id))
}

/// Java's `minecraftHandsWanted()`.
pub fn minecraft_hands_wanted() -> bool {
    known_mods();
    any_true(&kinds::MINECRAFT_HANDS, built_in_mod_support())
}

/// Java's `minecraftHandsWanted(player, leftArm)`.
pub fn minecraft_hands_wanted_for(player: &PlayerSnapshot, left_arm: bool) -> bool {
    minecraft_hands_wanted() || arm_looks::hand_for(player, left_arm)
}

/// Java's `armorOnArmsByAnotherMod(player, leftArm)`.
pub fn armor_on_arms_by_another_mod_for(player: &PlayerSnapshot, left_arm: bool) -> bool {
    known_mods();
    let flag = built_in_mod_support();
    any_true(&kinds::HIDE_ARMOR, flag)
        || (flag && known_mods::armor_on_arms() && minecraft_hands_wanted_for(player, left_arm))
}

/// Java's `armorOnArmsByAnotherMod()`.
pub fn armor_on_arms_by_another_mod() -> bool {
    known_mods();
    let flag = built_in_mod_support();
    any_true(&kinds::HIDE_ARMOR, flag)
        || (flag && known_mods::armor_on_arms() && any_true(&kinds::MINECRAFT_HANDS, true))
}

/// Java's `disabledNow`.
pub fn disabled_now() -> bool {
    any_true(&kinds::DISABLE, built_in_mod_support())
}

/// Java's `leftToMinecraft`: the stack is left to Minecraft by the
/// rules files or by either leave-items registry. (The port's
/// `rule_files::matches` takes the selector `Look` and pack-entry
/// flag explicitly; the look is built from the stack alone, the
/// class/tag facts being the stack-facts module's to supply.)
pub fn left_to_minecraft(stack: &ItemSnapshot) -> bool {
    let flag = built_in_mod_support();
    let mut look = super::selector::Look::of(stack, Default::default(), Default::default());
    rule_files::matches(stack, &mut look, flag, false, false)
        || test(&kinds::ITEMS, stack, flag)
        || test(&kinds::BOTH_HANDS_ITEMS, stack, flag)
}

/// Java's `bothHandsLeftToMinecraft`.
pub fn both_hands_left_to_minecraft(stack: &ItemSnapshot) -> bool {
    let flag = built_in_mod_support();
    let mut look = super::selector::Look::of(stack, Default::default(), Default::default());
    rule_files::matches(stack, &mut look, flag, true, false)
        || test(&kinds::BOTH_HANDS_ITEMS, stack, flag)
}

/// Java's `handLeftToMinecraft`: any hand condition leaves this
/// hand to Minecraft. (Java also returns early for a non-local
/// player; see the module docs.)
pub fn hand_left_to_minecraft(player: &PlayerSnapshot, main_hand: bool) -> bool {
    if kinds::HANDS.is_empty() && KNOWN_MODS_ADDED.with(|added| added.get()) {
        return false;
    }
    known_mods();
    let flag = built_in_mod_support();
    for reg in kinds::HANDS.list() {
        if reg.counts(flag) {
            if let Some(left) = kind::call(&kinds::HANDS, &reg, |when| when(player, main_hand)) {
                if left {
                    return true;
                }
            }
        }
    }
    false
}

/// Java's `armsHidden`.
pub fn arms_hidden() -> bool {
    known_mods();
    any_true(&kinds::HIDE_ARMS, built_in_mod_support())
}

/// Java's `flamesFor`: the first flame look that answers.
pub fn flames_for(player: &PlayerSnapshot) -> Option<Flames> {
    known_mods();
    if kinds::FLAMES.is_empty() {
        return None;
    }
    let flag = built_in_mod_support();
    for reg in kinds::FLAMES.list() {
        if reg.counts(flag) {
            if let Some(flames) = kind::call(&kinds::FLAMES, &reg, |look| look(player)) {
                if flames.is_some() {
                    return flames;
                }
            }
        }
    }
    None
}

/// Java's `allowsClip`: every animation filter must allow the
/// clip.
pub fn allows_clip(clip: &str, left_arm: bool) -> bool {
    if kinds::ANIMATIONS.is_empty() {
        return true;
    }
    let flag = built_in_mod_support();
    for reg in kinds::ANIMATIONS.list() {
        if reg.counts(flag) {
            if let Some(allowed) =
                kind::call(&kinds::ANIMATIONS, &reg, |filter| filter(clip, left_arm))
            {
                if !allowed {
                    return false;
                }
            }
        }
    }
    true
}

/// Java's `punchyOn`: the mod's master switch
/// (`PunchyConfig.isModEnabled`).
pub fn punchy_on() -> bool {
    crate::current_config().enable_mod
}

/// Java's `builtInModSupport`: the Built-in Mod Support setting;
/// unset counts as on.
pub fn built_in_mod_support() -> bool {
    crate::current_config().built_in_mod_support != Some(false)
}

/// Java's `anyTrue`: any counting supplier in the kind says yes.
pub fn any_true(kind: &Kind<BooleanSupplier>, punchys: bool) -> bool {
    if kind.is_empty() {
        return false;
    }
    for reg in kind.list() {
        if reg.counts(punchys) {
            if let Some(yes) = kind::call(kind, &reg, |when| when()) {
                if yes {
                    return true;
                }
            }
        }
    }
    false
}

/// Java's private `test`: any counting predicate in the kind
/// matches the stack.
fn test(kind: &Kind<ItemPredicate>, stack: &ItemSnapshot, punchys: bool) -> bool {
    if kind.is_empty() {
        return false;
    }
    for reg in kind.list() {
        if reg.counts(punchys) {
            if let Some(matches) = kind::call(kind, &reg, |predicate| predicate(stack)) {
                if matches {
                    return true;
                }
            }
        }
    }
    false
}

/// Java's `knownMods`: register the known mods' built-in support
/// once, under the `punchy/`-registering flag so their ids are
/// accepted.
pub fn known_mods() {
    if KNOWN_MODS_ADDED.with(|added| added.get()) {
        return;
    }
    KNOWN_MODS_ADDED.with(|added| added.set(true));
    PUNCHYS_REGISTERING.with(|flag| flag.set(true));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(known_mods::register));
    PUNCHYS_REGISTERING.with(|flag| flag.set(false));
    if let Err(payload) = result {
        log::warn!(
            "Punchy: could not register the known mods' built-in support: {}",
            kind::panic_line(&*payload)
        );
    }
}
