//! Port of `punchy.client.api.ClipRules`: compiling the two
//! clip-related rule kinds of a rule file — `clip_remaps` and
//! `item_display` — into registrations on a `rule_kinds::Plan`.
//!
//! Entry parsing and gates are the sibling rule compiler's own
//! helpers (`rule_kinds::entries`, `rule_kinds::gates`), exactly
//! as Java's `ClipRules` calls `RuleKinds.entries` /
//! `RuleKinds.gates`. The registered values are the sibling rule
//! forms: a `clip_remaps::RuleRemap` (as the public
//! `ClipRemap` callback) for `kinds::CLIP_REMAPS`, and a
//! `held_item_looks::RuleLook` (as the public `HeldItemLook`)
//! for `kinds::HELD_ITEM_LOOKS`.
//!
//! One seam: `RuleLook` needs a `GameFacts` for materializing the
//! shown stack (`Entry::answer` → `newStack`). The live adapter
//! is the integrator's `McGameFacts`; rules compiled here carry
//! [`DisplayFacts`], whose `new_stack` builds the snapshot of the
//! named item directly — it cannot validate that the id names a
//! real item (Java's registry-backed `newStack` returns null for
//! unknown ids, and the entry then warns once and never answers),
//! so an integrator that has the live facts should rebuild the
//! look with them.

use std::rc::Rc;

use serde_json::{Map, Value};

use crate::client::state::snapshot::{ItemSnapshot, PlayerSnapshot};

use super::clip_remaps::{Entry as RemapEntry, RuleRemap};
use super::game_facts::GameFacts;
use super::held_item_looks::{Entry as DisplayEntry, RuleLook};
use super::kinds;
use super::rule_kinds::{self, Plan};
use super::selector::Selector;

/// Java's `ClipRules.compile`: compile both kinds of one rule
/// object into the plan. `namespace` is unused by the Java method
/// (kept for call-site parity with the other rule compilers).
pub fn compile(plan: &mut Plan, rule: &Map<String, Value>, source: &str, _namespace: &str) {
    clip_remaps(
        plan,
        &rule_kinds::entries(rule.get("clip_remaps"), source, "clip_remaps"),
        source,
    );
    item_display(
        plan,
        &rule_kinds::entries(rule.get("item_display"), source, "item_display"),
        source,
    );
}

/// Java's `clipRemaps`: entries with a gate and a non-empty
/// `clips` map, sorted by priority descending, registered as one
/// [`RuleRemap`].
fn clip_remaps(plan: &mut Plan, entries: &[Map<String, Value>], source: &str) {
    let mut list: Vec<RemapEntry> = Vec::new();
    for entry in entries {
        let Some(gates) = rule_kinds::gates(entry, source) else {
            continue;
        };
        match entry.get("clips").and_then(Value::as_object) {
            Some(clips) if !clips.is_empty() => {
                let mut map = std::collections::HashMap::new();
                for (name, target) in clips {
                    if let Some(target) = target.as_str() {
                        if !target.trim().is_empty() && !name.trim().is_empty() {
                            map.insert(name.trim().to_string(), target.trim().to_string());
                        }
                    }
                }
                if map.is_empty() {
                    log::warn!(
                        "Punchy: a clip_remaps entry in {source} names no clip to find instead, so it was skipped"
                    );
                } else {
                    let priority =
                        entry.get("priority").and_then(Value::as_i64).unwrap_or(0) as i32;
                    list.push(RemapEntry {
                        gates,
                        clips: map,
                        priority,
                    });
                }
            }
            _ => {
                log::warn!(
                    "Punchy: a clip_remaps entry in {source} needs clips (a map of clip names), so it was skipped"
                );
            }
        }
    }
    if !list.is_empty() {
        list.sort_by(|a, b| b.priority.cmp(&a.priority));
        let remap = RuleRemap::new(list);
        plan.add("clip_remaps", &kinds::CLIP_REMAPS, None, remap.into_remap());
    }
}

/// Java's `itemDisplay`: entries need `held` (a selector) and
/// `show` (an item id or `none`); the gate is built from the
/// entry with `held` and `show` removed, as Java does.
fn item_display(plan: &mut Plan, entries: &[Map<String, Value>], source: &str) {
    let mut list: Vec<DisplayEntry> = Vec::new();
    for entry in entries {
        let selector = entry.get("held").and_then(Selector::of);
        let show = entry
            .get("show")
            .filter(|value| matches!(value, Value::String(_) | Value::Number(_) | Value::Bool(_)))
            .map(|value| match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            })
            .filter(|text| !text.trim().is_empty());
        match (selector, show) {
            (Some(selector), Some(show)) if !selector.is_empty() => {
                let mut stripped = entry.clone();
                stripped.remove("held");
                stripped.remove("show");
                if let Some(gates) = rule_kinds::gates(&stripped, source) {
                    let show = show.trim().to_string();
                    list.push(DisplayEntry::new(
                        selector,
                        gates,
                        if show.eq_ignore_ascii_case("none") {
                            None
                        } else {
                            Some(show)
                        },
                    ));
                }
            }
            _ => {
                log::warn!(
                    "Punchy: an item_display entry in {source} needs held (a selector) and show (none or an item id), so it was skipped"
                );
            }
        }
    }
    if !list.is_empty() {
        let look = RuleLook::new(list, Rc::new(DisplayFacts));
        plan.add(
            "item_display",
            &kinds::HELD_ITEM_LOOKS,
            None,
            look.into_look(super::stack_facts::get()),
        );
    }
}

/// The `GameFacts` a compiled `item_display` look carries (see
/// the module docs): only `new_stack` is meaningful — it builds
/// the named item's snapshot; every other answer is the neutral
/// one.
pub struct DisplayFacts;

impl GameFacts for DisplayFacts {
    fn local_player(&self) -> Option<&PlayerSnapshot> {
        None
    }

    fn camera_entity(&self) -> Option<&PlayerSnapshot> {
        None
    }

    fn first_person(&self) -> bool {
        false
    }

    fn invisible(&self, _player: &PlayerSnapshot) -> bool {
        false
    }

    fn held_stack(&self, _player: &PlayerSnapshot, _main_hand: bool) -> Option<ItemSnapshot> {
        None
    }

    fn item(&self, stack: &ItemSnapshot) -> Option<String> {
        if stack.is_empty() {
            None
        } else {
            Some(stack.id.clone())
        }
    }

    fn item_id(&self, stack: &ItemSnapshot) -> Option<String> {
        self.item(stack)
    }

    fn item_class(&self, _stack: &ItemSnapshot) -> Option<String> {
        None
    }

    fn has_item_tag(&self, _stack: &ItemSnapshot, _tag: &str) -> bool {
        false
    }

    fn chest_stack(&self, _player: &PlayerSnapshot) -> Option<ItemSnapshot> {
        None
    }

    fn new_stack(&self, item_id: &str) -> Option<ItemSnapshot> {
        let id = item_id.trim();
        if id.is_empty() {
            None
        } else {
            Some(ItemSnapshot::of(id))
        }
    }
}
