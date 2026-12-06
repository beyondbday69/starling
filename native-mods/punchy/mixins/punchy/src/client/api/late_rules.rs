//! Port of `punchy.client.api.LateRules`: the rule kinds compiled
//! last — `display_context` (which vanilla display context an
//! item renders with, per stack) and `keep_use_visuals` (items
//! whose vanilla use visuals Punchy must not replace). "Late"
//! because their kinds sit at the end of the registry's rule
//! surface; the compile order itself comes from `RuleKinds`.

use std::rc::Rc;

use serde_json::{Map, Value};

use super::rule_kinds::{self, Plan};
use super::selector::Selector;
use crate::client::api::kinds;
use crate::client::state::snapshot::ItemSnapshot;

/// The display contexts a `display_context` rule may name
/// (Java's `CONTEXTS`).
pub const CONTEXTS: [&str; 7] = [
    "thirdperson",
    "firstperson",
    "fixed",
    "ground",
    "gui",
    "head",
    "none",
];

/// Java's `LateRules.compile`.
pub fn compile(plan: &mut Plan, rule: &Map<String, Value>, source: &str, _namespace: &str) {
    for entry in rule_kinds::entries(rule.get("display_context"), source, "display_context") {
        display_context(plan, &entry, source);
    }
    for entry in rule_kinds::entries(rule.get("keep_use_visuals"), source, "keep_use_visuals") {
        keep_use_visuals(plan, &entry, source);
    }
}

fn display_context(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = rule_kinds::gates(entry, source) else {
        return;
    };
    let selector = Selector::of(&Value::Object(entry.clone()));
    let as_context = entry
        .get("as")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_lowercase());
    match (selector, as_context) {
        (Some(selector), Some(context)) if CONTEXTS.contains(&context.as_str()) => {
            let gates = Rc::new(gates);
            plan.add(
                "display_context",
                &kinds::ITEM_DISPLAY,
                None,
                Rc::new(move |stack: &ItemSnapshot, _left_arm: bool| {
                    if selector.matches(stack) && gates.holds() {
                        Some(context.clone())
                    } else {
                        None
                    }
                }),
            );
        }
        _ => {
            log::warn!(
                "Punchy: a display_context entry in {source} needs items, tags or classes and as: one of {}, so it was skipped",
                CONTEXTS.join(", ")
            );
        }
    }
}

fn keep_use_visuals(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = rule_kinds::gates(entry, source) else {
        return;
    };
    let Some(selector) = Selector::of(&Value::Object(entry.clone())) else {
        log::warn!(
            "Punchy: a keep_use_visuals entry in {source} needs items, tags or classes, so it was skipped"
        );
        return;
    };
    let gates = Rc::new(gates);
    plan.add(
        "keep_use_visuals",
        &kinds::KEEP_USE_VISUALS,
        None,
        Rc::new(move |stack: &ItemSnapshot| selector.matches(stack) && gates.holds()),
    );
}
