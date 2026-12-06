//! Port of `punchy.client.api.ItemAsks`: the questions the
//! engine asks the registered API looks/rules about a stack —
//! its kind, its roles, equip-change rules, attack combo rules,
//! pose modifiers, movement states, and whether the off arm
//! should show.
//!
//! Every query walks its registry (`kinds::ITEM_KIND`,
//! `ITEM_ROLE`, `EQUIP`, `ATTACK`, `ITEM_POSE`, `ITEM_DISPLAY`,
//! `KEEP_USE_VISUALS`, `MOVEMENT_STATE`, `OFF_ARM`) in registry
//! order, skipping registrations that do not count under the
//! config's built-in-mod-support flag, and returns the first
//! non-`None` answer. Invocation goes through
//! [`kind::call`](super::kind::call), which carries Java's
//! `Budget` timing, busy guard, and `Throwable`-catch-and-drop.
//! Java's `Object` stack is the port's `ItemSnapshot`, and the
//! player the looks receive is the tick's `PlayerSnapshot`.
//!
//! Tri-state answers keep Java's nullable-`Boolean` shape as
//! `Option<bool>` / `Option<String>` / `Option<i32>` (`None` =
//! no registered look had an opinion).

use std::cell::Cell;
use std::collections::HashSet;
use std::sync::Mutex;

use crate::client::state::snapshot::{Hand, ItemSnapshot, PlayerSnapshot};
use crate::config::punchy_config::PunchyConfig;

use super::kind;
use super::kinds;

thread_local! {
    /// Java's `applyingPose` re-entrancy guard.
    static APPLYING_POSE: Cell<bool> = const { Cell::new(false) };
}

/// Kind names already warned about (Java's `UNKNOWN_KINDS`).
static UNKNOWN_KINDS: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Java's `ItemAsks.kind(stack)`: the stack's Punchy kind
/// (upper-cased, trimmed), or `None` when no look names one.
pub fn kind(stack: &ItemSnapshot, config: &PunchyConfig) -> Option<String> {
    if kinds::ITEM_KIND.is_empty() {
        return None;
    }
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::ITEM_KIND.list() {
        if !reg.counts(flag) {
            continue;
        }
        if let Some(Some(s)) = kind::call(&kinds::ITEM_KIND, &reg, |look| look(stack)) {
            if !s.is_empty() {
                return Some(s.trim().to_uppercase());
            }
        }
    }
    None
}

/// Java's `unknownKind(name)`: warn once per name that a caller
/// used a kind name Punchy does not know.
pub fn unknown_kind(name: &str) {
    let mut guard = UNKNOWN_KINDS.lock().unwrap_or_else(|e| e.into_inner());
    let set = guard.get_or_insert_with(HashSet::new);
    if set.insert(name.to_string()) {
        log::warn!(
            "Punchy API: {name} is not a Punchy item kind (SWORD, AXE, BOW, FOOD ...), so it was ignored"
        );
    }
}

/// Java's `ItemAsks.role(stack, role)`.
pub fn role(stack: &ItemSnapshot, role: &str, config: &PunchyConfig) -> Option<bool> {
    if kinds::ITEM_ROLE.is_empty() {
        return None;
    }
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::ITEM_ROLE.list() {
        if !reg.counts(flag) {
            continue;
        }
        if let Some(Some(answer)) = kind::call(&kinds::ITEM_ROLE, &reg, |look| look(stack, role)) {
            return Some(answer);
        }
    }
    None
}

/// Java's `ItemAsks.equipChanged(before, after)`.
pub fn equip_changed(
    before: &ItemSnapshot,
    after: &ItemSnapshot,
    config: &PunchyConfig,
) -> Option<bool> {
    if kinds::EQUIP.is_empty() {
        return None;
    }
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::EQUIP.list() {
        if !reg.counts(flag) {
            continue;
        }
        if let Some(Some(answer)) =
            kind::call(&kinds::EQUIP, &reg, |rules| rules.changed(before, after))
        {
            return Some(answer);
        }
    }
    None
}

/// Java's `ItemAsks.equipSkip(before, after, mainHand)`:
/// false when no rule decides.
pub fn equip_skip(
    before: &ItemSnapshot,
    after: &ItemSnapshot,
    main_hand: bool,
    config: &PunchyConfig,
) -> bool {
    if kinds::EQUIP.is_empty() {
        return false;
    }
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::EQUIP.list() {
        if !reg.counts(flag) {
            continue;
        }
        if let Some(Some(answer)) = kind::call(&kinds::EQUIP, &reg, |rules| {
            rules.skip(before, after, main_hand)
        }) {
            return answer;
        }
    }
    false
}

/// Java's `ItemAsks.comboIndex(stack, mainHand, clipCount)`:
/// the chosen combo clip index clamped to `[0, clipCount - 1]`,
/// or -1 when no attack rule chooses.
pub fn combo_index(
    stack: &ItemSnapshot,
    main_hand: bool,
    clip_count: i32,
    config: &PunchyConfig,
) -> i32 {
    if kinds::ATTACK.is_empty() {
        return -1;
    }
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::ATTACK.list() {
        if !reg.counts(flag) {
            continue;
        }
        if let Some(Some(index)) = kind::call(&kinds::ATTACK, &reg, |rules| {
            rules.combo_index(stack, main_hand, clip_count)
        }) {
            return index.clamp(0, clip_count - 1);
        }
    }
    -1
}

/// Java's `ItemAsks.unthrottled(stack)`.
pub fn unthrottled(stack: &ItemSnapshot, config: &PunchyConfig) -> bool {
    attack_flag(stack, config, true)
}

/// Java's `ItemAsks.swingsAtAir(stack)`.
pub fn swings_at_air(stack: &ItemSnapshot, config: &PunchyConfig) -> bool {
    attack_flag(stack, config, false)
}

fn attack_flag(stack: &ItemSnapshot, config: &PunchyConfig, unthrottled_flag: bool) -> bool {
    if kinds::ATTACK.is_empty() {
        return false;
    }
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::ATTACK.list() {
        if !reg.counts(flag) {
            continue;
        }
        let answer = kind::call(&kinds::ATTACK, &reg, |rules| {
            if unthrottled_flag {
                rules.unthrottled(stack)
            } else {
                rules.swings_at_air(stack)
            }
        });
        if let Some(Some(answer)) = answer {
            return answer;
        }
    }
    false
}

/// Java's `ItemAsks.hasPoseModifiers()`: pose modifiers are
/// registered and we are not already inside one.
pub fn has_pose_modifiers() -> bool {
    !kinds::ITEM_POSE.is_empty() && !APPLYING_POSE.with(Cell::get)
}

/// Java's `ItemAsks.display(stack, leftArm)`: the item-display
/// context string the first registered look names.
pub fn display(stack: &ItemSnapshot, left_arm: bool, config: &PunchyConfig) -> Option<String> {
    if kinds::ITEM_DISPLAY.is_empty() {
        return None;
    }
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::ITEM_DISPLAY.list() {
        if !reg.counts(flag) {
            continue;
        }
        if let Some(Some(answer)) =
            kind::call(&kinds::ITEM_DISPLAY, &reg, |look| look(stack, left_arm))
        {
            return Some(answer);
        }
    }
    None
}

/// Java's `ItemAsks.keepsUseVisuals(stack)`: any registered
/// predicate keeps this stack's use visuals.
pub fn keeps_use_visuals(stack: &ItemSnapshot, config: &PunchyConfig) -> bool {
    if kinds::KEEP_USE_VISUALS.is_empty() {
        return false;
    }
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::KEEP_USE_VISUALS.list() {
        if !reg.counts(flag) {
            continue;
        }
        if let Some(true) = kind::call(&kinds::KEEP_USE_VISUALS, &reg, |predicate| predicate(stack))
        {
            return true;
        }
    }
    false
}

/// Java's `ItemAsks.modifyPose(stack, leftArm, pose)`: run
/// every pose modifier over `pose`, in *reverse* registry order
/// (Java walks the array backwards), under the re-entrancy
/// guard. Returns true when at least one modifier ran.
pub fn modify_pose(
    stack: &ItemSnapshot,
    left_arm: bool,
    pose: &mut [f32],
    config: &PunchyConfig,
) -> bool {
    if kinds::ITEM_POSE.is_empty() || APPLYING_POSE.with(Cell::get) {
        return false;
    }
    let flag = config.built_in_mod_support_effective();
    let regs = kinds::ITEM_POSE.list();
    let mut ran = false;
    APPLYING_POSE.with(|cell| cell.set(true));
    for reg in regs.iter().rev() {
        if !reg.counts(flag) {
            continue;
        }
        if kind::call(&kinds::ITEM_POSE, reg, |modifier| {
            modifier(stack, left_arm, pose)
        })
        .is_some()
        {
            ran = true;
        }
    }
    APPLYING_POSE.with(|cell| cell.set(false));
    ran
}

/// Java's `ItemAsks.movementState(state)`: the named movement
/// state's value from the first look that has one. The state
/// name is normalized (trim, lower-case, `-` → `_`), as in
/// Java. `player` is the tick's snapshot (Java resolves the
/// local player through `GameFacts` first and answers `None`
/// when there is none).
pub fn movement_state(player: &PlayerSnapshot, state: &str, config: &PunchyConfig) -> Option<bool> {
    if !player.in_world || kinds::MOVEMENT_STATE.is_empty() {
        return None;
    }
    let normalized = state.trim().to_ascii_lowercase().replace('-', "_");
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::MOVEMENT_STATE.list() {
        if !reg.counts(flag) {
            continue;
        }
        if let Some(Some(answer)) = kind::call(&kinds::MOVEMENT_STATE, &reg, |look| {
            look(player, &normalized)
        }) {
            return Some(answer);
        }
    }
    None
}

/// Java's `ItemAsks.offArmVisible()`: should the off arm show?
///
/// This is the decision Stage 4's boat driver needs (it
/// substituted `None` — no opinion — for it): it walks the
/// `kinds::OFF_ARM` looks in registry order and returns the
/// first non-`None` answer, skipping registrations that do not
/// count under the config's built-in-mod-support flag. With no
/// looks registered, no player in the world, or no look holding
/// an opinion, the answer is `None` and the caller keeps its
/// own default — Java's tri-state exactly.
pub fn off_arm_visible(snapshot: &PlayerSnapshot, config: &PunchyConfig) -> Option<bool> {
    if kinds::OFF_ARM.is_empty() {
        return None;
    }
    if !snapshot.in_world {
        return None;
    }
    let flag = config.built_in_mod_support_effective();
    for reg in kinds::OFF_ARM.list() {
        if !reg.counts(flag) {
            continue;
        }
        if let Some(Some(answer)) = kind::call(&kinds::OFF_ARM, &reg, |look| look(snapshot)) {
            return Some(answer);
        }
    }
    None
}

/// Java's `ItemAsks.describeHeld()`: the debug description of
/// both held stacks — for each non-empty hand, its item id,
/// whether it is left to Minecraft, its kind, and the four
/// probed roles. `left_to_minecraft` is the registry group's
/// decision (Java's `ApiRegistry.leftToMinecraft`; the port's
/// is `api_registry::left_to_minecraft`, which callers pass
/// in). `None` when both hands are empty (or there is no
/// player).
pub fn describe_held(
    snapshot: &PlayerSnapshot,
    config: &PunchyConfig,
    left_to_minecraft: &dyn Fn(&ItemSnapshot) -> bool,
) -> Option<String> {
    if !snapshot.in_world {
        return None;
    }
    let mut out = String::new();
    for hand in [Hand::Main, Hand::Off] {
        let main = hand == Hand::Main;
        let stack = snapshot.item_in_hand(hand);
        if stack.is_empty() {
            continue;
        }
        out.push_str("      ");
        out.push_str(if main { "main hand " } else { "off hand " });
        out.push_str(&stack.id);
        out.push_str(": left to Minecraft ");
        out.push_str(if left_to_minecraft(stack) {
            "true"
        } else {
            "false"
        });
        if let Some(k) = kind(stack, config) {
            out.push_str(", kind ");
            out.push_str(&k);
        }
        for role_name in ["consume", "spear", "throwable", "thrown_charge"] {
            if let Some(answer) = role(stack, role_name, config) {
                out.push_str(", ");
                out.push_str(role_name);
                out.push(' ');
                out.push_str(if answer { "true" } else { "false" });
            }
        }
        out.push('\n');
    }
    if out.is_empty() { None } else { Some(out) }
}
