//! Port of `punchy.client.api.ValueRules`: the `variables`
//! section of a rule object, compiled into `Variables.Def`s on
//! the plan under the `PACK_VARIABLES` kind.
//!
//! Grammar (Java's `define`): each entry of `variables` is an
//! object with exactly one driver — `expr` (an expression string,
//! plus optional `smooth`), `count` (a moment name, plus
//! `reset` / `wrap`), `add` (an `{on, amount}` object, plus
//! `decay`) or `set` (a `{on, to}` object) — and optional `min` /
//! `max` clamps. `amount` / `to` may be the literal string
//! `"value"` to take the moment's value. Names are pack names
//! (namespaced by the rule's namespace when they carry no `:`).
//! A count/add/set definition whose moment name is empty is
//! skipped, as in Java.

use std::rc::Rc;

use serde_json::{Map, Value};

use super::expr;
use super::kinds;
use super::moments;
use super::rule_kinds::Plan;
use super::variables::Def;

/// Java's `ValueRules.compile`: fold the rule's `variables`
/// object into the plan.
pub fn compile(plan: &mut Plan, rule: &Map<String, Value>, source: &str, namespace: &str) {
    let Some(element) = rule.get("variables") else {
        return;
    };
    if element.is_null() {
        return;
    }
    let Some(object) = element.as_object() else {
        log::warn!("Punchy: variables in {source} is not an object, so it was skipped");
        return;
    };
    for (key, value) in object {
        let name = super::rule_kinds::pack_name(key, namespace);
        let Some(definition) = value.as_object() else {
            log::warn!(
                "Punchy: the variable {name} in {source} is not an object, so it \
                 was skipped"
            );
            continue;
        };
        if let Some(def) = define(&name, definition, source) {
            plan.add("variables", &kinds::PACK_VARIABLES, Some(name), def);
        }
    }
}

/// Java's `define`: one variable definition, or `None` when it
/// is malformed or names no moment.
fn define(name: &str, d: &Map<String, Value>, source: &str) -> Option<Def> {
    let mut def;
    if d.contains_key("expr") {
        let Some(program) = expr::compile(&text(d.get("expr"))) else {
            log::warn!(
                "Punchy: the variable {name} in {source} has an expr that cannot \
                 be read, so it was skipped"
            );
            return None;
        };
        def = Def::new(name.to_string(), super::variables::KIND_EXPR);
        def.program = Some(Rc::new(program));
        def.smooth = number(d.get("smooth"), 0.0).max(0.0);
    } else if d.contains_key("count") {
        def = Def::new(name.to_string(), super::variables::KIND_COUNT);
        def.moment = Some(moments::name_of(&text(d.get("count"))));
        def.reset = number(d.get("reset"), 0.0).max(0.0);
        def.wrap = d.get("wrap").and_then(Value::as_bool).unwrap_or(false);
    } else if let Some(Value::Object(add)) = d.get("add") {
        def = Def::new(name.to_string(), super::variables::KIND_ADD);
        def.moment = moment_of(add);
        value_of(&mut def, add.get("amount"), 1.0);
        def.decay = number(d.get("decay"), 0.0).max(0.0);
    } else if let Some(Value::Object(set)) = d.get("set") {
        def = Def::new(name.to_string(), super::variables::KIND_SET);
        def.moment = moment_of(set);
        value_of(&mut def, set.get("to"), 0.0);
    } else {
        log::warn!(
            "Punchy: the variable {name} in {source} needs expr, count, add or \
             set, so it was skipped"
        );
        return None;
    }
    let usable = def.kind == super::variables::KIND_EXPR
        || def
            .moment
            .as_deref()
            .map(|moment| !moment.is_empty())
            .unwrap_or(false);
    if !usable {
        log::warn!(
            "Punchy: the variable {name} in {source} names no moment in on, so \
             it was skipped"
        );
        return None;
    }
    def.min = if d.contains_key("min") {
        number(d.get("min"), f64::NAN)
    } else {
        f64::NAN
    };
    def.max = if d.contains_key("max") {
        number(d.get("max"), f64::NAN)
    } else {
        f64::NAN
    };
    Some(def)
}

/// Java's `momentOf`: the `on` moment name, normalized.
fn moment_of(object: &Map<String, Value>) -> Option<String> {
    match object.get("on") {
        Some(Value::String(text)) => Some(moments::name_of(text)),
        _ => None,
    }
}

/// Java's `valueOf`: a numeric amount, or `"value"` for the
/// moment's own value.
fn value_of(def: &mut Def, element: Option<&Value>, fallback: f64) {
    def.amount = fallback;
    if let Some(element) = element {
        if let Some(number) = element.as_f64() {
            def.amount = number;
        } else if let Some(text) = element.as_str() {
            if text.trim().eq_ignore_ascii_case("value") {
                def.use_value = true;
            }
        }
    }
}

/// Java's `text`: a primitive's string, else empty.
fn text(element: Option<&Value>) -> String {
    match element {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        _ => String::new(),
    }
}

/// Java's `number`: a primitive's double, else the fallback.
fn number(element: Option<&Value>, fallback: f64) -> f64 {
    match element {
        Some(value) => value
            .as_f64()
            .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
            .unwrap_or(fallback),
        None => fallback,
    }
}
