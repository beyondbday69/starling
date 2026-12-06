//! Port of `punchy.client.api.ArmRules`: the rule-file compiler
//! for the arm-visibility rule kinds — `hide_layers`,
//! `hide_hands_while_using` and `hot_items` — plus the shared
//! `Side` arm selector (`left` / `right` / `main` / `off` /
//! `both`) every arm rule kind uses, and the
//! `use_minecraft_hands`-with-an-arm registration other rule
//! kinds delegate here.
//!
//! Divergence: Java's `hide_hands_while_using` supplier read the
//! local player's use stack through `GameFacts` at call time.
//! The port reads it through a probe the glue installs with
//! [`install_use_stack_probe`] (host data as a callback); with
//! no probe installed the supplier is false. `Side::allows`
//! takes the player as a parameter where Java read the global
//! `PlayerFacts.leftHanded` — the snapshot's main arm is the
//! same fact.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Map, Value};

use super::gates::Gates;
use super::rule_kinds::{self, Plan};
use super::selector::Selector;
use crate::client::api::kinds;
use crate::client::state::snapshot::{Arm, ItemSnapshot, PlayerSnapshot};

/// Which arm(s) a rule entry applies to (Java's `ArmRules.Side`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Side {
    which: u8,
}

const BOTH: u8 = 0;
const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const MAIN: u8 = 3;
const OFF: u8 = 4;

impl Side {
    /// Java's `Side.of`: parse the entry's `arm` value (absent
    /// means `both`); `None` — with Java's warning — for a name
    /// Punchy does not know.
    pub fn of(element: Option<&Value>, source: &str, kind: &str) -> Option<Side> {
        let text = element
            .and_then(Value::as_str)
            .map(|s| s.trim().to_lowercase())
            .unwrap_or_else(|| "both".to_string());
        match text.as_str() {
            "both" => Some(Side { which: BOTH }),
            "left" => Some(Side { which: LEFT }),
            "right" => Some(Side { which: RIGHT }),
            "main" => Some(Side { which: MAIN }),
            "off" => Some(Side { which: OFF }),
            _ => {
                log::warn!(
                    "Punchy: {kind} in {source} has the arm {text}, which is not left, right, main, off or both, so the entry was skipped"
                );
                None
            }
        }
    }

    pub fn is_both(&self) -> bool {
        self.which == BOTH
    }

    /// Java's `Side.allows`: does this side cover `left_arm` for
    /// a player whose main arm comes from the snapshot?
    pub fn allows(&self, left_arm: bool, player: &PlayerSnapshot) -> bool {
        let left_handed = player.main_arm == Arm::Left;
        match self.which {
            LEFT => left_arm,
            RIGHT => !left_arm,
            MAIN => left_arm == left_handed,
            OFF => left_arm != left_handed,
            _ => true,
        }
    }
}

/// Java's `ArmRules.layerBit`: the hidden-layer bit for a layer
/// name (0 for a name Punchy does not know). `arm` is the union
/// of every arm layer.
pub fn layer_bit(name: &str) -> i32 {
    match name.trim().to_lowercase().as_str() {
        "skin" => 1,
        "sleeve" => 2,
        "armor" => 4,
        "burn" => 8,
        "frost" => 16,
        "mud" => 32,
        "sweat" => 64,
        "flames" => 128,
        "item" => 256,
        "overlays" => 512,
        "arm" => 767,
        _ => 0,
    }
}

type UseStackProbe = Rc<dyn Fn() -> Option<ItemSnapshot>>;

thread_local! {
    static USE_STACK_PROBE: RefCell<Option<UseStackProbe>> = const { RefCell::new(None) };
}

/// Install the probe `hide_hands_while_using` suppliers read the
/// local player's use stack through (Java's `GameFacts` read;
/// see the module note).
pub fn install_use_stack_probe(probe: UseStackProbe) {
    USE_STACK_PROBE.with(|stored| *stored.borrow_mut() = Some(probe));
}

fn current_use_stack() -> Option<ItemSnapshot> {
    USE_STACK_PROBE.with(|stored| stored.borrow().as_ref().and_then(|probe| probe()))
}

/// Java's `ArmRules.compile`: compile the arm rule kinds of one
/// rule object into the plan.
pub fn compile(plan: &mut Plan, rule: &Map<String, Value>, source: &str, _namespace: &str) {
    for entry in rule_kinds::entries(rule.get("hide_layers"), source, "hide_layers") {
        hide_layers(plan, &entry, source);
    }
    for entry in rule_kinds::entries(
        rule.get("hide_hands_while_using"),
        source,
        "hide_hands_while_using",
    ) {
        hide_hands_while_using(plan, &entry, source);
    }
    for entry in rule_kinds::entries(rule.get("hot_items"), source, "hot_items") {
        hot_items(plan, &entry, source);
    }
}

fn hide_layers(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = rule_kinds::gates(entry, source) else {
        return;
    };
    let mut bits = 0i32;
    for name in Selector::strings(entry.get("layers")) {
        let bit = layer_bit(&name);
        if bit == 0 {
            log::warn!(
                "Punchy: hide_layers in {source} names the layer {name}, which Punchy does not know, so it was left out"
            );
        }
        bits |= bit;
    }
    let Some(side) = Side::of(entry.get("arm"), source, "hide_layers") else {
        return;
    };
    if bits == 0 {
        log::warn!("Punchy: a hide_layers entry in {source} names no layer, so it was skipped");
        return;
    }
    let gates = Rc::new(gates);
    plan.add(
        "hide_layers",
        &kinds::HIDE_LAYERS,
        None,
        Rc::new(move |player: &PlayerSnapshot, left_arm: bool| {
            if side.allows(left_arm, player) && gates.holds() {
                bits
            } else {
                0
            }
        }),
    );
}

/// Java's `ArmRules.minecraftHandsForArm`: register a
/// per-arm `useMinecraftHandsFor` condition from an entry whose
/// arm is not `both`.
pub fn minecraft_hands_for_arm(
    plan: &mut Plan,
    key: &str,
    entry: &Map<String, Value>,
    gates: Gates,
    source: &str,
) {
    let Some(side) = Side::of(entry.get("arm"), source, key) else {
        return;
    };
    let gates = Rc::new(gates);
    plan.add(
        key,
        &kinds::MINECRAFT_HANDS_FOR,
        None,
        Rc::new(move |player: &PlayerSnapshot, left_arm: bool| {
            side.allows(left_arm, player) && gates.holds()
        }),
    );
}

fn hot_items(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = rule_kinds::gates(entry, source) else {
        return;
    };
    let Some(selector) = Selector::of(&Value::Object(entry.clone())) else {
        log::warn!(
            "Punchy: a hot_items entry in {source} needs items, tags or classes, so it was skipped"
        );
        return;
    };
    let gates = Rc::new(gates);
    plan.add(
        "hot_items",
        &kinds::HOT_ITEMS,
        None,
        Rc::new(move |stack: &ItemSnapshot| selector.matches(stack) && gates.holds()),
    );
}

fn hide_hands_while_using(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = rule_kinds::gates(entry, source) else {
        return;
    };
    let Some(selector) = Selector::of(&Value::Object(entry.clone())) else {
        log::warn!(
            "Punchy: a hide_hands_while_using entry in {source} needs items, tags or classes, so it was skipped"
        );
        return;
    };
    let gates = Rc::new(gates);
    plan.add(
        "hide_hands_while_using",
        &kinds::HIDE_HANDS,
        None,
        Rc::new(move || match current_use_stack() {
            Some(stack) => selector.matches(&stack) && gates.holds(),
            None => false,
        }),
    );
}
