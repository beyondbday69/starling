//! Port of `punchy.client.api.RuleKinds`: compiling one rule
//! object into a [`Plan`] of registry entries — the boolean kinds
//! (`use_minecraft_hands`, `hide_arms`, `hide_armor_on_arms`,
//! `disable_punchy`), `leave_hands_to_minecraft`, `flames`,
//! `kind`, `item_roles`, `attack`, `equip`, `filter_clips`, the
//! `conditions` and `moments` name maps, `camera_kicks`, and the
//! `take_away` list — and delegating the remaining sections to
//! their own compilers (`value_rules` here; `clip_rules`,
//! `arm_rules`, `look_rules` and `late_rules` in the rules group
//! proper, called with the same plan).
//!
//! A plan is a list of pending registrations: each item knows
//! its kind name (for diagnostics), its registry kind and the
//! value to put, and [`Plan::register`] puts them all under the
//! rule's id at one origin (1 = rule file, 2 = code, Java's
//! `Reg.FILE` / `Reg.DATA`). Values that are callbacks in Java
//! (gated suppliers, looks, rule objects) are the port's
//! `punchy_api` trait objects / closures over the port's
//! snapshots, built exactly where Java builds its lambdas, with
//! the same gates and selectors captured.
//!
//! Divergences: Java's `Gates` caches `holds()` for 50 ms; the
//! port's `gates::Gates` is the gates group's type and carries
//! the same cache. `equip`'s changed test reads `EquipFacts`
//! (the facts group's trait, registered like `StackFacts`).
//! Sections whose compilers live in sibling rule modules are
//! invoked through those modules' `compile` functions.

use std::collections::HashSet;
use std::rc::Rc;

use serde_json::{Map, Value};

use crate::api::punchy_api;
use crate::client::state::snapshot::{ItemSnapshot, PlayerSnapshot};

use super::camera_kicks;
use super::conditions::{self, Cond};
use super::equip_facts;
use super::gates::Gates;
use super::kind::Kind;
use super::moments;
use super::selector::Selector;
use super::{kinds, value_rules};

/// One pending registration (Java's `RuleKinds.Item`): the
/// registry write, deferred until the plan registers.
struct Item {
    register: Rc<dyn Fn(&str, i32)>,
}

impl Item {
    fn put(&self, id: &str, origin: i32) {
        (self.register)(id, origin);
    }
}

/// Java's `RuleKinds.Plan`: everything one rule object compiles
/// to, under one rule id.
pub struct Plan {
    pub rule_id: String,
    items: Vec<Item>,
    /// Ids (all `punchy/…`) this rule takes away.
    pub take_away: HashSet<String>,
    /// The kind names this plan contributes, in first-use order.
    pub kinds: Vec<String>,
}

impl Plan {
    pub fn new(rule_id: String) -> Self {
        Self {
            rule_id,
            items: Vec::new(),
            take_away: HashSet::new(),
            kinds: Vec::new(),
        }
    }

    /// Java's `Plan.add`: queue `value` for `kind` under `name`
    /// (Java's typed add; the registry write is captured so the
    /// heterogeneous kinds share one item list).
    pub fn add<T: Clone + 'static>(
        &mut self,
        kind_name: &str,
        kind: &'static Kind<T>,
        name: Option<String>,
        value: T,
    ) {
        self.items.push(Item {
            register: Rc::new(move |id, origin| {
                kind.put_rule(id, name.as_deref(), value.clone(), origin);
            }),
        });
        if !self.kinds.iter().any(|held| held == kind_name) {
            self.kinds.push(kind_name.to_string());
        }
    }

    /// Whether the plan carries any registry items (Java's
    /// `!plan.items.isEmpty()` check in `RuleFiles.install`).
    pub fn has_items(&self) -> bool {
        !self.items.is_empty()
    }

    /// Java's `Plan.isEmpty`.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.take_away.is_empty()
    }

    /// Java's `Plan.register`: put every item at `origin`.
    pub fn register(&self, origin: i32) {
        for item in &self.items {
            item.put(&self.rule_id, origin);
        }
    }
}

/// Java's `RuleKinds.compile`: compile one rule object.
pub fn compile(rule: &Map<String, Value>, source: &str, rule_id: &str) -> Plan {
    let mut plan = Plan::new(rule_id.to_string());
    let namespace = namespace_of(rule_id, source);
    for key in [
        "use_minecraft_hands",
        "hide_arms",
        "hide_armor_on_arms",
        "disable_punchy",
    ] {
        for entry in entries(rule.get(key), source, key) {
            boolean_kind(&mut plan, key, &entry, source);
        }
    }
    for entry in entries(
        rule.get("leave_hands_to_minecraft"),
        source,
        "leave_hands_to_minecraft",
    ) {
        leave_hands(&mut plan, &entry, source);
    }
    for entry in entries(rule.get("flames"), source, "flames") {
        flames(&mut plan, &entry, source);
    }
    for entry in entries(rule.get("kind"), source, "kind") {
        kind(&mut plan, &entry, source);
    }
    for entry in entries(rule.get("item_roles"), source, "item_roles") {
        role(&mut plan, &entry, source);
    }
    for entry in entries(rule.get("attack"), source, "attack") {
        attack(&mut plan, &entry, source);
    }
    for entry in entries(rule.get("equip"), source, "equip") {
        equip(&mut plan, &entry, source);
    }
    for entry in entries(rule.get("filter_clips"), source, "filter_clips") {
        filter_clips(&mut plan, &entry, source);
    }
    conditions_section(&mut plan, rule.get("conditions"), source, &namespace);
    moments_section(&mut plan, rule.get("moments"), source, &namespace);
    for entry in entries(rule.get("camera_kicks"), source, "camera_kicks") {
        camera_kick(&mut plan, &entry, source);
    }
    value_rules::compile(&mut plan, rule, source, &namespace);
    compile_clip_rules(&mut plan, rule, source, &namespace);
    super::arm_rules::compile(&mut plan, rule, source, &namespace);
    super::look_rules::compile(&mut plan, rule, source, &namespace);
    super::late_rules::compile(&mut plan, rule, source, &namespace);
    for taken in Selector::strings(rule.get("take_away")) {
        let taken = taken.trim().to_string();
        if taken.starts_with("punchy/") {
            plan.take_away.insert(taken);
        } else {
            log::warn!(
                "Punchy: take_away in {source} names {taken}, but it only takes \
                 away Punchy's own punchy/ ids, so it was skipped"
            );
        }
    }
    plan
}

/// `ClipRules.compile` registers its remaps and item-display
/// looks directly into this plan (the port's clip compiler takes
/// the shared plan, not a reduced one), so this is a delegation.
fn compile_clip_rules(plan: &mut Plan, rule: &Map<String, Value>, source: &str, namespace: &str) {
    super::clip_rules::compile(plan, rule, source, namespace);
}

/// Java's `namespaceOf`: the pack namespace a rule's names
/// default to — the rule id after `rules/`, else the source's
/// prefix before `:`, else the rule id's first segment.
pub fn namespace_of(rule_id: &str, source: &str) -> String {
    if let Some(rest) = rule_id.strip_prefix("rules/") {
        return rest.to_string();
    }
    if let Some(colon) = source.find(':') {
        if colon > 0 && !source.starts_with("code ") {
            return source[..colon].to_lowercase();
        }
    }
    match rule_id.find('/') {
        Some(slash) if slash > 0 => rule_id[..slash].to_lowercase(),
        _ => rule_id.to_lowercase(),
    }
}

/// Java's `entries`: an entry or a list of entries; non-object
/// members are skipped with a warning.
pub fn entries(element: Option<&Value>, source: &str, kind: &str) -> Vec<Map<String, Value>> {
    let mut out = Vec::new();
    match element {
        None | Some(Value::Null) => {}
        Some(Value::Object(object)) => out.push(object.clone()),
        Some(Value::Array(items)) => {
            for item in items {
                match item.as_object() {
                    Some(object) => out.push(object.clone()),
                    None => log::warn!(
                        "Punchy: an entry of {kind} in {source} is not an object, \
                         so it was skipped"
                    ),
                }
            }
        }
        Some(_) => {
            log::warn!("Punchy: {kind} in {source} is not a list of entries, so it was skipped")
        }
    }
    out
}

/// Java's `gates`: the entry's gates, or `None` when a required
/// mod is missing.
pub fn gates(entry: &Map<String, Value>, source: &str) -> Option<Gates> {
    if !Gates::mods_present(entry.get("requires_mods")) {
        return None;
    }
    Some(Gates::of(entry, source))
}

/// A gate shared into a callback: `Gates::holds` is `&mut self`
/// (its 50 ms cache), so callbacks hold it behind a `RefCell`,
/// as the sibling rule compilers do.
pub type SharedGates = Rc<std::cell::RefCell<Gates>>;

pub fn shared(gates: Gates) -> SharedGates {
    Rc::new(std::cell::RefCell::new(gates))
}

/// Whether a shared gate currently holds.
pub fn holds(gates: &SharedGates) -> bool {
    gates.borrow_mut().holds()
}

/// A gated boolean supplier (Java's `gates::holds`).
fn gated(gates: &SharedGates) -> Rc<dyn Fn() -> bool> {
    let gates = gates.clone();
    Rc::new(move || holds(&gates))
}

fn boolean_kind(plan: &mut Plan, key: &str, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = gates(entry, source) else {
        return;
    };
    let arm = entry
        .get("arm")
        .and_then(Value::as_str)
        .map(|arm| arm.trim().to_lowercase());
    if let Some(arm) = &arm {
        if arm != "both" {
            if key == "use_minecraft_hands" {
                super::arm_rules::minecraft_hands_for_arm(plan, key, entry, gates, source);
            } else {
                log::warn!(
                    "Punchy: the arm key of {key} in {source} has no meaning for \
                     it (only use_minecraft_hands takes one), so the entry was \
                     skipped"
                );
            }
            return;
        }
    }
    if key == "disable_punchy"
        && gates
            .cond()
            .map(|cond| conditions::reads(Some(cond), "minecraft_hands"))
            .unwrap_or(false)
    {
        log::warn!(
            "Punchy: disable_punchy in {source} refers to minecraft_hands, which \
             depends on Punchy being on, so it was skipped"
        );
        return;
    }
    let supplier = gated(&shared(gates));
    match key {
        "use_minecraft_hands" => plan.add(key, &kinds::MINECRAFT_HANDS, None, supplier),
        "hide_arms" => plan.add(key, &kinds::HIDE_ARMS, None, supplier),
        "hide_armor_on_arms" => plan.add(key, &kinds::HIDE_ARMOR, None, supplier),
        _ => plan.add(key, &kinds::DISABLE, None, supplier),
    }
}

fn leave_hands(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = gates(entry, source) else {
        return;
    };
    let gates = shared(gates);
    let hand = entry
        .get("hand")
        .and_then(Value::as_str)
        .map(|hand| hand.trim().to_lowercase())
        .unwrap_or_else(|| "both".to_string());
    let main_ok = hand != "off";
    let off_ok = hand != "main";
    let look: punchy_api::HandCondition =
        Rc::new(move |_player: &PlayerSnapshot, main_hand: bool| {
            (if main_hand { main_ok } else { off_ok }) && holds(&gates)
        });
    plan.add("leave_hands_to_minecraft", &kinds::HANDS, None, look);
}

fn flames(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = gates(entry, source) else {
        return;
    };
    let gates = shared(gates);
    let sprites = Selector::strings(entry.get("sprites"));
    if sprites.len() != 2 {
        log::warn!("Punchy: flames in {source} needs two sprites, so the entry was skipped");
        return;
    }
    let mut tint = -1i32;
    if let Some(text) = entry.get("tint").and_then(Value::as_str) {
        match color(text) {
            Some(parsed) => tint = parsed,
            None => log::warn!(
                "Punchy: the tint of flames in {source} is not #RRGGBB or \
                 #AARRGGBB, so it was left out"
            ),
        }
    }
    let flames = punchy_api::Flames::of(&sprites[0], &sprites[1]).tint(tint);
    let look: punchy_api::FlameLook = Rc::new(move |_player: &PlayerSnapshot| {
        if holds(&gates) {
            Some(flames.clone())
        } else {
            None
        }
    });
    plan.add("flames", &kinds::FLAMES, None, look);
}

/// Java's `RuleKinds.color`: `#RRGGBB` (alpha FF) or `#AARRGGBB`
/// as an ARGB int, `None` when malformed.
pub fn color(text: &str) -> Option<i32> {
    let digits = text.trim().strip_prefix('#').unwrap_or(text.trim());
    match digits.len() {
        6 => i64::from_str_radix(digits, 16)
            .ok()
            .map(|value| (0xFF00_0000i64 | value) as i32),
        8 => i64::from_str_radix(digits, 16)
            .ok()
            .map(|value| value as i32),
        _ => None,
    }
}

/// A selector over a snapshot stack, resolved through the facts
/// seam (Java's `selector.matches(stack)` against the live
/// stack): the glue supplies the stack's look and facts.
fn selector_matches(selector: &Selector, stack: &ItemSnapshot) -> bool {
    let facts = super::stack_facts::get();
    let mut look = super::selector::Look::of(stack, HashSet::new(), stack_tags(stack));
    selector.matches_with(stack, &mut look, facts.as_ref())
}

/// The stack's tag set: the snapshot carries no tags, so the
/// facts seam resolves them (empty here — see the report seam:
/// the glue's facts implementation owns tag membership, and
/// tag-only selectors are matched by `mc_stack_facts`-backed
/// looks the glue builds).
fn stack_tags(_stack: &ItemSnapshot) -> HashSet<String> {
    HashSet::new()
}

fn kind(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = gates(entry, source) else {
        return;
    };
    let gates = shared(gates);
    let selector = Selector::of(&Value::Object(entry.clone()));
    let as_kind = entry
        .get("as")
        .and_then(Value::as_str)
        .map(|text| text.trim().to_uppercase());
    match (selector, as_kind) {
        (Some(selector), Some(as_kind)) => {
            let look: punchy_api::ItemKindLook = Rc::new(move |stack: &ItemSnapshot| {
                if selector_matches(&selector, stack) && holds(&gates) {
                    Some(as_kind.clone())
                } else {
                    None
                }
            });
            plan.add("kind", &kinds::ITEM_KIND, None, look);
        }
        _ => log::warn!(
            "Punchy: a kind entry in {source} needs \"as\" and items, tags or \
             classes, so it was skipped"
        ),
    }
}

fn role(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = gates(entry, source) else {
        return;
    };
    let gates = shared(gates);
    let selector = Selector::of(&Value::Object(entry.clone()));
    let role = entry
        .get("role")
        .and_then(Value::as_str)
        .map(|text| text.trim().to_lowercase());
    let not = entry
        .get("not")
        .and_then(Value::as_str)
        .map(|text| text.trim().to_lowercase());
    match (selector, role, not) {
        (Some(selector), role, not) if role.is_some() || not.is_some() => {
            let look: punchy_api::ItemRoleLook =
                Rc::new(move |stack: &ItemSnapshot, asked: &str| {
                    let asked = asked.to_lowercase();
                    if role.as_deref() == Some(asked.as_str())
                        && selector_matches(&selector, stack)
                        && holds(&gates)
                    {
                        Some(true)
                    } else if not.as_deref() == Some(asked.as_str())
                        && selector_matches(&selector, stack)
                        && holds(&gates)
                    {
                        Some(false)
                    } else {
                        None
                    }
                });
            plan.add("item_roles", &kinds::ITEM_ROLE, None, look);
        }
        _ => log::warn!(
            "Punchy: an item_roles entry in {source} needs \"role\" or \"not\" \
             and items, tags or classes, so it was skipped"
        ),
    }
}

fn attack(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = gates(entry, source) else {
        return;
    };
    let gates = shared(gates);
    let selector = Selector::of(&Value::Object(entry.clone()));
    let unthrottled = entry
        .get("unthrottled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let swings_at_air = entry
        .get("swings_at_air")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    match selector {
        Some(selector) if unthrottled || swings_at_air => {
            let rules = AttackRule {
                selector,
                gates,
                unthrottled,
                swings_at_air,
            };
            plan.add(
                "attack",
                &kinds::ATTACK,
                None,
                Rc::new(rules) as Rc<dyn punchy_api::AttackRules>,
            );
        }
        _ => log::warn!(
            "Punchy: an attack entry in {source} needs items, tags or classes \
             and unthrottled or swings_at_air, so it was skipped"
        ),
    }
}

struct AttackRule {
    selector: Selector,
    gates: SharedGates,
    unthrottled: bool,
    swings_at_air: bool,
}

impl punchy_api::AttackRules for AttackRule {
    fn unthrottled(&self, stack: &ItemSnapshot) -> Option<bool> {
        if self.unthrottled && selector_matches(&self.selector, stack) && holds(&self.gates) {
            Some(true)
        } else {
            None
        }
    }

    fn swings_at_air(&self, stack: &ItemSnapshot) -> Option<bool> {
        if self.swings_at_air && selector_matches(&self.selector, stack) && holds(&self.gates) {
            Some(true)
        } else {
            None
        }
    }
}

fn equip(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = gates(entry, source) else {
        return;
    };
    let gates = shared(gates);
    let selector = Selector::of(&Value::Object(entry.clone()));
    let skip = entry.get("skip").and_then(Value::as_bool).unwrap_or(false);
    let ignore_components = Selector::strings(entry.get("ignore_components"));
    let ignore_nbt = Selector::strings(entry.get("ignore_nbt"));
    let changed_by_components = Selector::strings(entry.get("changed_by_components"));
    let changed_by_nbt = Selector::strings(entry.get("changed_by_nbt"));
    let any_lists = !ignore_components.is_empty()
        || !ignore_nbt.is_empty()
        || !changed_by_components.is_empty()
        || !changed_by_nbt.is_empty();
    if !skip && !any_lists {
        return;
    }
    let Some(selector) = selector else {
        log::warn!(
            "Punchy: an equip entry in {source} needs items, tags or classes, \
             so it was skipped"
        );
        return;
    };
    let rules = EquipRule {
        selector,
        gates,
        skip,
        ignore_components,
        ignore_nbt,
        changed_by_components,
        changed_by_nbt,
        any_lists,
    };
    plan.add(
        "equip",
        &kinds::EQUIP,
        None,
        Rc::new(rules) as Rc<dyn punchy_api::EquipRules>,
    );
}

struct EquipRule {
    selector: Selector,
    gates: SharedGates,
    skip: bool,
    ignore_components: Vec<String>,
    ignore_nbt: Vec<String>,
    changed_by_components: Vec<String>,
    changed_by_nbt: Vec<String>,
    any_lists: bool,
}

impl punchy_api::EquipRules for EquipRule {
    fn changed(&self, before: &ItemSnapshot, after: &ItemSnapshot) -> Option<bool> {
        if !self.any_lists
            || !(selector_matches(&self.selector, before)
                || selector_matches(&self.selector, after))
            || !holds(&self.gates)
        {
            return None;
        }
        let facts = equip_facts::get();
        if (!self.changed_by_components.is_empty() || !self.changed_by_nbt.is_empty())
            && facts.as_ref().is_some_and(|facts| {
                facts.differs(
                    before,
                    after,
                    &self.changed_by_components,
                    &self.changed_by_nbt,
                )
            })
        {
            Some(true)
        } else if (!self.ignore_components.is_empty() || !self.ignore_nbt.is_empty())
            && facts.as_ref().is_some_and(|facts| {
                facts.same_except(before, after, &self.ignore_components, &self.ignore_nbt)
            })
        {
            Some(false)
        } else {
            None
        }
    }

    fn skip(&self, before: &ItemSnapshot, after: &ItemSnapshot, _main_hand: bool) -> Option<bool> {
        if self.skip
            && (selector_matches(&self.selector, before) || selector_matches(&self.selector, after))
            && holds(&self.gates)
        {
            Some(true)
        } else {
            None
        }
    }
}

fn filter_clips(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = gates(entry, source) else {
        return;
    };
    let gates = shared(gates);
    let globs: Vec<String> = Selector::strings(entry.get("clips"))
        .iter()
        .map(|clip| clip.trim().to_string())
        .collect();
    if globs.is_empty() {
        log::warn!("Punchy: a filter_clips entry in {source} needs clips, so it was skipped");
        return;
    }
    let filter: punchy_api::ClipFilter = Rc::new(move |query: &punchy_api::ClipQuery| {
        for glob in &globs {
            if super::selector::glob_match(glob, query.clip(), false) {
                return !holds(&gates);
            }
        }
        true
    });
    plan.add("filter_clips", &kinds::CLIP_FILTERS, None, filter);
}

fn conditions_section(plan: &mut Plan, element: Option<&Value>, source: &str, namespace: &str) {
    match element {
        None | Some(Value::Null) => {}
        Some(Value::Object(object)) => {
            for (key, value) in object {
                let name = pack_name(key, namespace);
                let cond = conditions::from_json(value, &format!("{source} ({name})"));
                plan.add("conditions", &kinds::PACK_CONDITIONS, Some(name), cond);
            }
        }
        Some(_) => log::warn!("Punchy: conditions in {source} is not an object, so it was skipped"),
    }
}

fn moments_section(plan: &mut Plan, element: Option<&Value>, source: &str, namespace: &str) {
    match element {
        None | Some(Value::Null) => {}
        Some(Value::Object(object)) => {
            for (key, value) in object {
                let name = pack_name(key, namespace);
                let Some(definition) = value.as_object() else {
                    log::warn!(
                        "Punchy: the moment {name} in {source} is not an object, \
                         so it was skipped"
                    );
                    continue;
                };
                let here = format!("{source} ({name})");
                let mut from: HashSet<String> = HashSet::new();
                for raw in Selector::strings(definition.get("on")) {
                    from.insert(moments::name_of(&raw));
                }
                for raw in Selector::strings(definition.get("any")) {
                    from.insert(moments::name_of(&raw));
                }
                let mut edge: Option<Cond> = None;
                let mut edge_is_start = true;
                if definition.contains_key("starts") {
                    edge = Some(conditions::from_json(
                        definition.get("starts").unwrap_or(&Value::Null),
                        &here,
                    ));
                } else if definition.contains_key("ends") {
                    edge = Some(conditions::from_json(
                        definition.get("ends").unwrap_or(&Value::Null),
                        &here,
                    ));
                    edge_is_start = false;
                }
                if from.is_empty() && edge.is_none() {
                    log::warn!(
                        "Punchy: the moment {name} in {source} needs on, any, \
                         starts or ends, so it was skipped"
                    );
                    continue;
                }
                let min = if definition.contains_key("min_value") {
                    number(definition.get("min_value"), f64::NEG_INFINITY)
                } else {
                    f64::NEG_INFINITY
                };
                let max = if definition.contains_key("max_value") {
                    number(definition.get("max_value"), f64::INFINITY)
                } else {
                    f64::INFINITY
                };
                let when = if definition.contains_key("when") {
                    Some(conditions::from_json(
                        definition.get("when").unwrap_or(&Value::Null),
                        &here,
                    ))
                } else {
                    None
                };
                let def = moments::Def::new(
                    name.clone(),
                    from.into_iter().collect(),
                    min,
                    max,
                    when,
                    edge,
                    edge_is_start,
                );
                plan.add("moments", &kinds::MOMENT_DEFS, Some(name), def);
            }
        }
        Some(_) => log::warn!("Punchy: moments in {source} is not an object, so it was skipped"),
    }
}

fn camera_kick(plan: &mut Plan, entry: &Map<String, Value>, source: &str) {
    let Some(gates) = gates(entry, source) else {
        return;
    };
    let Some(on) = entry.get("on").filter(|value| value.is_string()) else {
        log::warn!(
            "Punchy: a camera_kicks entry in {source} needs \"on\" (a moment), \
             so it was skipped"
        );
        return;
    };
    let Some(spec) = camera_kicks::Spec::parse(&Value::Object(entry.clone()), source) else {
        return;
    };
    let min = if entry.contains_key("min_value") {
        number(entry.get("min_value"), f64::NEG_INFINITY)
    } else {
        f64::NEG_INFINITY
    };
    let max = if entry.contains_key("max_value") {
        number(entry.get("max_value"), f64::INFINITY)
    } else {
        f64::INFINITY
    };
    let rule = camera_kicks::Rule {
        on: moments::name_of(on.as_str().unwrap_or_default()),
        min,
        max,
        spec,
        gates,
    };
    plan.add("camera_kicks", &kinds::CAMERA_KICKS, None, rule);
}

/// Java's `packName`: a name with no `:` is namespaced.
pub fn pack_name(raw: &str, namespace: &str) -> String {
    let name = raw.trim().to_lowercase();
    if name.contains(':') {
        name
    } else {
        format!("{namespace}:{name}")
    }
}

/// Java's `number`: a value's double, else the fallback.
pub fn number(element: Option<&Value>, fallback: f64) -> f64 {
    element
        .and_then(|value| {
            value
                .as_f64()
                .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
        })
        .unwrap_or(fallback)
}

/// Java's `describe`: the plan's kind set plus its take-away set.
pub fn describe(plan: &Plan) -> String {
    let mut text = format!("{:?}", plan.kinds.iter().collect::<HashSet<_>>());
    if !plan.take_away.is_empty() {
        text.push_str(&format!(" take_away {:?}", plan.take_away));
    }
    text
}

/// Java's `array`: the element when it is an array, else empty.
pub fn array(element: Option<&Value>) -> Vec<Value> {
    match element {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    }
}
