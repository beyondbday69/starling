//! Port of `punchy.client.api.RuleFiles`: the `punchy_rules`
//! rule files — parsing, installing, the code-supplied rules
//! (`ApiV3.rules`), and the leave-to-Minecraft matching over the
//! parsed selectors.
//!
//! Seams: Java reads rule files through a `ResourceManager`
//! (that walk is `rule_reader`, over abstract `(pack id, path,
//! text)` inputs) and parses through a `Reader`; the port parses
//! file *texts*. Everything downstream is the same: a file is one
//! rule object or a `{rules: [...]}` list; each rule is gated by
//! `requires_api` (this Punchy has API 3) and `requires_mods`,
//! compiles through `RuleKinds` (except Punchy's own built-in
//! rules, which carry only the leave-to-Minecraft selectors), and
//! registers its plan at origin 1 (files) or 2 (code).
//! Registry-wide origin removal on install/remove is the core
//! registry group's `kind::remove_origin_from_all` seam.
//! Matching reads a resolved `selector::Look` instead of Java's
//! `GameFacts`-backed look, and the per-item answer cache Java
//! keeps for 2 s is dropped (matching is pure over the look; the
//! generation counter still bumps on every cache clear, as
//! `Selector`'s Java cache keyed on it).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::Value;

use crate::client::state::snapshot::ItemSnapshot;

use super::gates::Gates;
use super::rule_kinds::{self, Plan};
use super::selector::{Look, Selector};

/// Java's `RuleFiles.FOLDER`.
pub const FOLDER: &str = "punchy_rules";
/// The API version this Punchy offers (Java's literal 3).
pub const API_VERSION: i32 = 3;

const FILE_HAND: i32 = 1;
const FILE_BOTH: i32 = 2;
const BUILT_IN_HAND: i32 = 4;
const BUILT_IN_BOTH: i32 = 8;
const BUILT_IN_HAND_UNLESS_PACK: i32 = 16;

/// Java's `TAG_ANSWER_NANOS` (the dropped cache's lifetime).
pub const TAG_ANSWER_NANOS: i64 = 2_000_000_000;

/// Java's `RuleFiles.Rule`: one parsed rule — its two
/// leave-to-Minecraft selectors and its compiled plan.
pub struct Rule {
    pub hand: Option<Selector>,
    pub both: Option<Selector>,
    pub punchys: bool,
    pub unless_pack_has_it: bool,
    pub plan: Option<Plan>,
    pub source: String,
}

thread_local! {
    static RULES: RefCell<Option<Vec<Rc<Rule>>>> = const { RefCell::new(None) };
    static BUILT_IN: RefCell<Option<Vec<Rc<Rule>>>> = const { RefCell::new(None) };
    static FROM_CODE: RefCell<HashMap<String, Vec<Rc<Rule>>>> = RefCell::new(HashMap::new());
    static SKIPPED_FOR_API: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static GENERATION: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    static TAKE_AWAY: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// Java's `clearCache` (called by `ApiRegistry.remove` and on
/// every install): bump the generation and drop cached answers.
pub fn clear_cache() {
    GENERATION.with(|generation| generation.set(generation.get() + 1));
}

/// Java's `generation`.
pub fn generation() -> i32 {
    GENERATION.with(|generation| generation.get())
}

/// Java's `unreadable`: log a rule file that could not be read.
pub fn unreadable(source: &str, error: &str) {
    log::warn!("Punchy: could not read the rule file {source}: {error}");
}

/// Java's `parse`: parse one rule file's text into rules.
pub fn parse(source: &str, text: &str, into: &mut Vec<Rc<Rule>>) {
    parse_inner(source, text, into, false, None);
}

fn parse_inner(
    source: &str,
    text: &str,
    into: &mut Vec<Rc<Rule>>,
    punchys: bool,
    code_id: Option<&str>,
) {
    let parsed = match serde_json::from_str::<Value>(text) {
        Ok(value) => value,
        Err(error) => {
            unreadable(source, &error.to_string());
            return;
        }
    };
    let Some(object) = parsed.as_object() else {
        log::warn!("Punchy: the rule file {source} is not a JSON object, so it was skipped");
        return;
    };
    match object.get("rules") {
        None => add_rule(source, object, into, punchys, code_id),
        Some(Value::Array(items)) => {
            for item in items {
                match item.as_object() {
                    Some(rule) => add_rule(source, rule, into, punchys, code_id),
                    None => log::warn!(
                        "Punchy: the rule file {source} has an entry of \"rules\" \
                         that is not an object; skipped it"
                    ),
                }
            }
        }
        Some(_) => log::warn!(
            "Punchy: in the rule file {source}, \"rules\" is not a list, so the \
             file was skipped"
        ),
    }
}

fn add_rule(
    source: &str,
    rule: &serde_json::Map<String, Value>,
    into: &mut Vec<Rc<Rule>>,
    punchys: bool,
    code_id: Option<&str>,
) {
    if !api_recent_enough(source, rule.get("requires_api")) {
        return;
    }
    if !Gates::mods_present(rule.get("requires_mods")) {
        return;
    }
    let hand = Selector::of_flagged(rule.get("leave_to_minecraft"), false);
    let both = Selector::of_flagged(rule.get("leave_both_hands_to_minecraft"), false);
    let plan = if punchys {
        None
    } else {
        Some(rule_kinds::compile(
            rule,
            source,
            &rule_id(rule, source, code_id),
        ))
    };
    let plan_useful = plan.as_ref().map(|plan| !plan.is_empty()).unwrap_or(false);
    if hand.is_some() || both.is_some() || plan_useful {
        let unless = punchys && rule.contains_key("unless_a_pack_has_it");
        into.push(Rc::new(Rule {
            hand,
            both,
            punchys,
            unless_pack_has_it: unless,
            plan,
            source: source.to_string(),
        }));
    }
}

/// Java's `ruleId`: the rule's own `id` (a `punchy/` id is
/// refused), else the code id, else `rules/<source prefix>`.
fn rule_id(rule: &serde_json::Map<String, Value>, source: &str, code_id: Option<&str>) -> String {
    if let Some(Value::String(id)) = rule.get("id") {
        if !id.trim().is_empty() {
            let id = id.trim();
            if !id.starts_with("punchy/") {
                return id.to_string();
            }
            log::warn!(
                "Punchy: a rule in {source} has the id {id}, but ids starting \
                 with punchy/ are Punchy's own, so the id was ignored"
            );
        }
    }
    if let Some(code_id) = code_id {
        return code_id.to_string();
    }
    let prefix = match source.find(':') {
        Some(colon) if colon > 0 => source[..colon].to_lowercase(),
        _ => "rules".to_string(),
    };
    format!("rules/{prefix}")
}

/// Java's `apiRecentEnough`: `requires_api` must be <= 3
/// (parsed as a double and rounded up; unparseable counts as
/// far-future). A skipped source is noted only once.
fn api_recent_enough(source: &str, need: Option<&Value>) -> bool {
    let Some(need) = need else { return true };
    if need.is_null() {
        return true;
    }
    let needed: i32 = match need {
        Value::Number(number) => number.as_f64().map(|v| v.ceil() as i32).unwrap_or(i32::MAX),
        Value::String(text) => text
            .trim()
            .parse::<f64>()
            .map(|v| v.ceil() as i32)
            .unwrap_or(i32::MAX),
        _ => i32::MAX,
    };
    if needed <= API_VERSION {
        return true;
    }
    let fresh = SKIPPED_FOR_API.with(|skipped| skipped.borrow_mut().insert(source.to_string()));
    if fresh {
        log::info!(
            "Punchy: skipped rules of {source} that need API version {} (this \
             Punchy has {API_VERSION})",
            match need {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            }
        );
    }
    false
}

/// Java's `install`: replace the file rules, drop every
/// origin-1 registration, register the new plans and refresh
/// the take-away set. `files` is the number of files read.
pub fn install(from_files: Vec<Rc<Rule>>, files: i32) {
    let count = from_files.len();
    RULES.with(|rules| *rules.borrow_mut() = Some(from_files));
    clear_cache();
    remove_origin_from_all(1, None);
    let mut lines: Vec<String> = Vec::new();
    let installed = RULES.with(|rules| rules.borrow().clone().unwrap_or_default());
    for rule in &installed {
        if let Some(plan) = &rule.plan {
            if plan.has_items() {
                plan.register(1);
                lines.push(format!(
                    "rules {} as {}: {}",
                    rule.source,
                    plan.rule_id,
                    rule_kinds::describe(plan)
                ));
            }
        }
    }
    super::diagnostics::set_rule_files(lines);
    refresh_take_away();
    if files > 0 {
        log::info!("Punchy: read {count} item rule(s) from {files} rule file(s)");
    }
}

/// Remove one origin's registrations from every kind (Java's
/// `for (Kind kind : Kind.all()) kind.removeOrigin(origin, id)`).
/// Seam: the port's `kind::AnyKind` surface does not yet carry
/// `remove_origin`; the wiring adds it there (mirroring
/// `remove_id`), and this is the only call site to reconnect.
fn remove_origin_from_all(origin: i32, id: Option<&str>) {
    for kind in super::kind::all_kinds() {
        kind.remove_origin(origin, id);
    }
}

/// Java's `refreshTakeAway`: the union of every live plan's
/// take-away set (what `Ids.takenByRules` receives in Java).
fn refresh_take_away() {
    let mut set: HashSet<String> = HashSet::new();
    RULES.with(|rules| {
        if let Some(rules) = rules.borrow().as_ref() {
            for rule in rules {
                if let Some(plan) = &rule.plan {
                    set.extend(plan.take_away.iter().cloned());
                }
            }
        }
    });
    FROM_CODE.with(|from_code| {
        for rules in from_code.borrow().values() {
            for rule in rules {
                if let Some(plan) = &rule.plan {
                    set.extend(plan.take_away.iter().cloned());
                }
            }
        }
    });
    TAKE_AWAY.with(|taken| *taken.borrow_mut() = set.clone());
    super::ids::set_taken_by_rules(&set);
}

/// The current take-away set (Java reads it through `Ids`).
pub fn take_away() -> HashSet<String> {
    TAKE_AWAY.with(|taken| taken.borrow().clone())
}

/// Java's `fromCode` (`ApiV3.rules`): replace a mod's
/// code-supplied rules with the rules in `json`.
pub fn from_code(id: &str, json: Option<&str>) {
    if !super::api_registry::accepted(id) {
        return;
    }
    removed_from_code(id);
    let Some(json) = json else { return };
    let mut list: Vec<Rc<Rule>> = Vec::new();
    parse_inner(&format!("code of {id}"), json, &mut list, false, Some(id));
    if list.is_empty() {
        return;
    }
    FROM_CODE.with(|from_code| {
        from_code.borrow_mut().insert(id.to_string(), list.clone());
    });
    for rule in &list {
        if let Some(plan) = &rule.plan {
            plan.register(2);
        }
    }
    refresh_take_away();
    clear_cache();
}

/// Java's `removedFromCode` (called by `ApiRegistry.remove`):
/// drop a mod's code rules and every origin-2 registration
/// under its id.
pub fn removed_from_code(id: &str) {
    let removed = FROM_CODE.with(|from_code| {
        let mut from_code = from_code.borrow_mut();
        if from_code.is_empty() {
            return false;
        }
        let keys: Vec<String> = from_code
            .keys()
            .filter(|key| child_of(key, id))
            .cloned()
            .collect();
        for key in &keys {
            from_code.remove(key);
        }
        !keys.is_empty()
    });
    if removed {
        remove_origin_from_all(2, Some(id));
        refresh_take_away();
        clear_cache();
    }
}

/// Java's `Ids.childOf`: an id is a child of `parent` when it
/// equals it or lives under it (`parent/…`).
fn child_of(id: &str, parent: &str) -> bool {
    id == parent || id.starts_with(&format!("{parent}/"))
}

/// Java's `codeLines`: diagnostics lines for code-supplied rules.
pub fn code_lines(id_or_none: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    FROM_CODE.with(|from_code| {
        for (id, rules) in from_code.borrow().iter() {
            if let Some(filter) = id_or_none {
                if !child_of(id, filter) {
                    continue;
                }
            }
            let mut kinds: Vec<String> = Vec::new();
            for rule in rules {
                if let Some(plan) = &rule.plan {
                    for kind in &plan.kinds {
                        if !kinds.contains(kind) {
                            kinds.push(kind.clone());
                        }
                    }
                }
                if rule.hand.is_some() && !kinds.iter().any(|k| k == "leave_to_minecraft") {
                    kinds.push("leave_to_minecraft".to_string());
                }
                if rule.both.is_some()
                    && !kinds.iter().any(|k| k == "leave_both_hands_to_minecraft")
                {
                    kinds.push("leave_both_hands_to_minecraft".to_string());
                }
            }
            out.push(format!(
                "{id} rules from code: {} rule(s) {kinds:?}",
                rules.len()
            ));
        }
    });
    out
}

/// Java's `matches`: does any rule leave this stack (or both
/// hands holding it) to Minecraft? `punchys` asks as Punchy's
/// own built-in support (which also honours the
/// unless-a-pack-has-it rules when `has_pack_entry` is false).
pub fn matches(
    stack: &ItemSnapshot,
    look: &mut Look,
    punchys: bool,
    both_only: bool,
    has_pack_entry: bool,
) -> bool {
    let _ = stack;
    let mut wanted = if both_only {
        FILE_BOTH
    } else {
        FILE_HAND | FILE_BOTH
    };
    if punchys {
        wanted |= if both_only {
            BUILT_IN_BOTH
        } else {
            BUILT_IN_HAND | BUILT_IN_BOTH
        };
    }
    let bits = compute(look);
    if bits & wanted != 0 {
        return true;
    }
    punchys && !both_only && bits & BUILT_IN_HAND_UNLESS_PACK != 0 && !has_pack_entry
}

/// Java's `bits`/`compute`: the leave bits over all rule sets.
fn compute(look: &mut Look) -> i32 {
    let mut bits = 0;
    RULES.with(|rules| {
        if let Some(rules) = rules.borrow().as_ref() {
            for rule in rules {
                bits |= test(rule, look, FILE_HAND, FILE_BOTH);
            }
        }
    });
    FROM_CODE.with(|from_code| {
        for rules in from_code.borrow().values() {
            for rule in rules {
                bits |= test(rule, look, FILE_HAND, FILE_BOTH);
            }
        }
    });
    for rule in built_in() {
        bits |= test(
            &rule,
            look,
            if rule.unless_pack_has_it {
                BUILT_IN_HAND_UNLESS_PACK
            } else {
                BUILT_IN_HAND
            },
            BUILT_IN_BOTH,
        );
    }
    bits
}

fn test(rule: &Rule, look: &mut Look, hand_bit: i32, both_bit: i32) -> i32 {
    let mut bits = 0;
    if let Some(hand) = &rule.hand {
        if hand.matches_look(look) {
            bits |= hand_bit;
        }
    }
    if let Some(both) = &rule.both {
        if both.matches_look(look) {
            bits |= both_bit;
        }
    }
    bits
}

/// Java's `builtIn`: Punchy's own leave rules, parsed once from
/// the embedded JSON (gun/zapper-style items other mods animate
/// themselves).
fn built_in() -> Vec<Rc<Rule>> {
    BUILT_IN.with(|built| {
        if let Some(list) = built.borrow().as_ref() {
            return list.clone();
        }
        let mut list: Vec<Rc<Rule>> = Vec::new();
        parse_inner(
            "Punchy's built-in rules",
            BUILT_IN_JSON,
            &mut list,
            true,
            None,
        );
        *built.borrow_mut() = Some(list.clone());
        list
    })
}

/// The built-in rules JSON, verbatim from Java's `builtIn`.
const BUILT_IN_JSON: &str = r#"{
  "rules": [
    {
      "leave_both_hands_to_minecraft": {
        "classes": [
          "com.tacz.guns.api.item.IGun",
          "com.tacz.guns.api.item.IAnimationItem",
          "com.atsuishio.superbwarfare.item.gun.GunItem",
          "com.vicmatskiv.pointblank.item.GunItem",
          "com.vicmatskiv.pointblank.item.ThrowableItem",
          "io.redspace.irons_artifice.item.GunItem"
        ]
      }
    },
    {
      "leave_to_minecraft": {
        "classes": [
          "com.simibubi.create.content.equipment.zapper.ZapperItem",
          "com.simibubi.create.content.equipment.potatoCannon.PotatoCannonItem",
          "com.simibubi.create.content.equipment.extendoGrip.ExtendoGripItem",
          "com.simibubi.create.foundation.item.CustomArmPoseItem"
        ],
        "items": [
          "create:potato_cannon",
          "create:extendo_grip",
          "create:handheld_worldshaper",
          "powergrid:portable_saw",
          "powergrid:portable_drill",
          "powergrid:electrozapper",
          "simulated:plunger_launcher",
          "cgs:flintlock",
          "cgs:revolver",
          "cgs:shotgun",
          "cgs:nailgun",
          "cgs:gatling",
          "cgs:blazegun",
          "cgs:launcher",
          "cgs:hammer",
          "cgs:frag_grenade",
          "createdieselgenerators:chemical_sprayer",
          "createdieselgenerators:chemical_sprayer_lighter",
          "exposure:camera",
          "exposure:photograph",
          "exposure:stacked_photographs"
        ]
      }
    }
  ]
}
"#;
