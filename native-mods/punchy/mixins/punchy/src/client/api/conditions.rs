//! Port of `punchy.client.api.Conditions`: the pack condition
//! language — the boolean tests rule files and clip gates are
//! written in.
//!
//! A condition is one of:
//!
//! - a **text form**: a bare name (`sprinting`, resolved against
//!   Punchy's own state names, then the registries), a built-in
//!   (`first_person`, `using_item`, `wet`, …), a namespaced name
//!   (`mymod:cast_ready`, resolved through the condition
//!   registries), an item condition (`mymod:charged@main` / `@off`
//!   / `@any`), or an inline form (`held=…`, `main_hand=…`,
//!   `worn.chest=…`, `mod=…`, `effect=…@level`, `dimension=a|b`,
//!   `vehicle=…`, `after=moment@seconds`), any of them negated
//!   with leading `!`s;
//! - a **JSON form**: a string (the text form), an array (all of),
//!   or an object with `all` / `any` / `not` / `states` /
//!   `not_states` / `after`+`for` / `held` / `main_hand` /
//!   `off_hand` / `worn` / `mods` / `expr` keys, plus Punchy's own
//!   variation keys (`health_below`, `block_detection`, …), which
//!   are collected into one own-variation test.
//!
//! [`Cond`] is Java's `Conditions.Cond` — the value type of
//! `kinds::PACK_CONDITIONS`. [`Cond::test`] takes no arguments, as
//! in Java: it evaluates against the thread's installed [`Facts`]
//! (see [`set_facts`]), which the integrator refreshes per tick —
//! [`Facts::from_snapshot`] builds one from a [`PlayerSnapshot`],
//! and the registry/moment/mod answers default to the real
//! modules (`kinds` registries, `moments::last_fired`,
//! `known_mods::loaded`, the `budget` clock), exactly the globals
//! Java reads. [`Cond::test_with`] evaluates against an explicit
//! `Facts` instead. Fields the snapshot does not carry yet (in
//! lava, frozen, invisible, effect levels, dimension, vehicle,
//! worn stacks) are gaps the glue closes by setting them on the
//! `Facts` it installs; absent, they read false, Java's answer
//! when its facts objects are missing.
//!
//! Selectors are the sibling `selector::Selector` (re-exported
//! here as [`ItemSelector`] for the name this class's docs use).

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use serde_json::{Map, Value};

use super::expr;
use super::{api_registry, budget, kind, kinds, known_mods, moments, selector};
use crate::client::state::snapshot::{ItemSnapshot, PlayerSnapshot};

/// Java's `KEEP_NANOS`: a named condition's answer is reused for
/// 50 ms.
pub const KEEP: Duration = Duration::from_millis(50);
/// Java's `MAX_DEPTH`: named-condition recursion limit.
pub const MAX_DEPTH: i32 = 12;
/// Java's `TEXT_CACHE_LIMIT`.
pub const TEXT_CACHE_LIMIT: usize = 1024;

/// Java's `OWN_KEYS`: the object keys that form an own-variation
/// test instead of a named sub-condition.
pub const OWN_KEYS: &[&str] = &[
    "health_below",
    "health_above",
    "health_percent_below",
    "food_below",
    "food_above",
    "min_fall_distance",
    "in_water",
    "inside_water",
    "weather_detection",
    "time_detection",
    "block_detection",
    "biome_detection",
];

/// The item selector type conditions build (the sibling
/// `selector::Selector`).
pub type ItemSelector = selector::Selector;

/// Everything a condition evaluation can read (see the module
/// docs). The closure fields default to the real modules'
/// answers; a caller overrides them to evaluate against a
/// hypothetical state.
#[derive(Clone)]
pub struct Facts {
    /// 0 = not using an item, 1 = main hand, 2 = off hand.
    pub using_hand: i32,
    pub in_lava: bool,
    pub in_rain: bool,
    pub wet: bool,
    pub frozen: bool,
    pub invisible: bool,
    pub left_handed: bool,
    pub screen_open: bool,
    pub first_person: bool,
    /// Java's `minecraft_hands` built-in (the API flag).
    pub minecraft_hands: bool,
    /// Held stacks: index 0 = main hand, 1 = off hand.
    pub held: [Option<ItemSnapshot>; 2],
    /// Worn stacks by Java's slot order (head, chest, legs, feet).
    pub worn: [Option<ItemSnapshot>; 4],
    /// Effect levels by effect id (absent = 0). `None` = ask
    /// `player_facts`.
    pub effect_level: Option<Rc<dyn Fn(&str) -> i32>>,
    pub dimension: Option<String>,
    pub vehicle: Option<String>,
    /// `KnownMods.loaded` (defaults to the real module).
    pub mod_loaded: Option<Rc<dyn Fn(&str) -> bool>>,
    /// `Moments.lastFired` in nanoseconds (0 = never), and the
    /// current time on the same (`budget`) clock. A zero
    /// `now_nanos` means "read the clock at test time".
    pub moment_last_nanos: Option<Rc<dyn Fn(&str) -> i64>>,
    pub now_nanos: i64,
    /// Punchy's own state names (`CustomAnimationResolver`'s
    /// tests, reached through the resolver the integrator
    /// installs — Java reaches them reflectively).
    pub own_state: Option<Rc<dyn Fn(&str) -> bool>>,
    /// Punchy's own variation test over the OWN_KEYS object.
    pub own_variation: Option<Rc<dyn Fn(&Value) -> bool>>,
}

impl Default for Facts {
    fn default() -> Self {
        Facts {
            using_hand: 0,
            in_lava: false,
            in_rain: false,
            wet: false,
            frozen: false,
            invisible: false,
            left_handed: false,
            screen_open: false,
            first_person: false,
            minecraft_hands: false,
            held: [None, None],
            worn: [None, None, None, None],
            effect_level: None,
            dimension: None,
            vehicle: None,
            mod_loaded: None,
            moment_last_nanos: None,
            now_nanos: 0,
            own_state: None,
            own_variation: None,
        }
    }
}

impl Facts {
    /// The facts a [`PlayerSnapshot`] carries. Java's `inRain` /
    /// `wet` are approximated by the snapshot's `raining` /
    /// `wetness` (the glue can override both); the fields listed
    /// as gaps in the module docs stay at their absent defaults.
    pub fn from_snapshot(snapshot: &PlayerSnapshot) -> Facts {
        use crate::client::state::snapshot::{Arm, Hand};
        Facts {
            using_hand: if !snapshot.using_item {
                0
            } else if snapshot.used_hand == Hand::Main {
                1
            } else {
                2
            },
            in_rain: snapshot.raining,
            wet: snapshot.wetness > 0.0,
            left_handed: snapshot.main_arm == Arm::Left,
            screen_open: snapshot.screen_open,
            first_person: snapshot.first_person,
            held: [
                Some(snapshot.main_hand.clone()),
                Some(snapshot.off_hand.clone()),
            ],
            now_nanos: budget::nanos(),
            ..Facts::default()
        }
    }

    /// The evaluation clock: the stamped time, or the live
    /// `budget` clock when unstamped.
    pub fn now(&self) -> i64 {
        if self.now_nanos != 0 {
            self.now_nanos
        } else {
            budget::nanos()
        }
    }

    fn effect_level(&self, id: &str) -> i32 {
        match &self.effect_level {
            Some(read) => read(id),
            None => super::player_facts::with(|facts| facts.effect_level(id)).unwrap_or(0),
        }
    }

    fn mod_loaded(&self, id: &str) -> bool {
        match &self.mod_loaded {
            Some(read) => read(id),
            None => known_mods::loaded(id),
        }
    }

    fn moment_last(&self, name: &str) -> i64 {
        match &self.moment_last_nanos {
            Some(read) => read(name),
            None => moments::last_fired(name),
        }
    }
}

// -- Module state (Java's statics) --------------------------------

thread_local! {
    static TEXTS: RefCell<HashMap<String, Cond>> = RefCell::new(HashMap::new());
    static MEMOS: RefCell<HashMap<String, (i64, bool)>> = RefCell::new(HashMap::new());
    static NOTED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static DEPTH: Cell<i32> = const { Cell::new(0) };
    static EPOCH: Cell<i32> = const { Cell::new(0) };
    static CHOOSING: RefCell<(Option<ItemSnapshot>, i32)> = RefCell::new((None, 0));
    static FACTS: RefCell<Facts> = RefCell::new(Facts::default());
}

/// Install the thread's current facts (the integrator refreshes
/// them per tick; Java reads the live client instead).
pub fn set_facts(facts: Facts) {
    FACTS.with(|current| *current.borrow_mut() = facts);
}

/// The thread's installed facts.
pub fn facts() -> Facts {
    FACTS.with(|current| current.borrow().clone())
}

/// Java's `note`: warn once per distinct message, capped at 200.
fn note(message: &str) {
    NOTED.with(|noted| {
        let mut noted = noted.borrow_mut();
        if noted.insert(message.to_string()) && noted.len() < 200 {
            log::warn!("Punchy: {message}");
        }
    });
}

/// Java's `Conditions.epoch()`: bumped whenever pushed conditions
/// or registrations change, so memoized gates can invalidate.
pub fn epoch() -> i32 {
    EPOCH.with(|epoch| epoch.get())
}

/// Java's `Conditions.removed(id)`: a mod's registrations went
/// away — memos clear and the epoch bumps.
pub fn removed(_id: &str) {
    MEMOS.with(|memos| memos.borrow_mut().clear());
    EPOCH.with(|epoch| epoch.set(epoch.get() + 1));
}

/// Java's `ownName`: the registry name for a condition of mod
/// `id` — the name itself when it already carries a namespace,
/// else `<id's root>:<name>`. Java throws for an empty name; here
/// that is the `Err`.
pub fn own_name(id: &str, name: &str) -> Result<String, String> {
    let name = name.trim().to_lowercase();
    if name.is_empty() {
        return Err("a condition needs a name".to_string());
    }
    if name.contains(':') {
        return Ok(name);
    }
    let root = match id.find('/') {
        Some(i) if i > 0 => &id[..i],
        _ => id,
    };
    Ok(format!("{}:{}", root.to_lowercase(), name))
}

/// Java's `Conditions.define`: register a pack-defined condition
/// in `kinds::PACK_CONDITIONS` under its (trimmed, lower-cased)
/// name and clear the named memos.
pub fn define(rule_id: &str, name: &str, cond: Cond, origin: i32) {
    kinds::PACK_CONDITIONS.put_rule(rule_id, Some(&name.trim().to_lowercase()), cond, origin);
    MEMOS.with(|memos| memos.borrow_mut().clear());
}

/// Java's `Conditions.choosing`: the stack/hand a clip choice is
/// being made for (item conditions read it before the live hands).
pub fn choosing(stack: &ItemSnapshot, hand: i32) {
    CHOOSING.with(|choosing| *choosing.borrow_mut() = (Some(stack.clone()), hand));
}

/// Java's `Conditions.doneChoosing`.
pub fn done_choosing() {
    CHOOSING.with(|choosing| *choosing.borrow_mut() = (None, 0));
}

/// Java's `Conditions.choosingMainHand`: true unless the choice is
/// explicitly for the off hand (hand code 2).
pub fn choosing_main_hand() -> bool {
    CHOOSING.with(|choosing| choosing.borrow().1 != 2)
}

fn choosing_stack() -> Option<ItemSnapshot> {
    CHOOSING.with(|choosing| choosing.borrow().0.clone())
}

fn choosing_hand() -> i32 {
    CHOOSING.with(|choosing| choosing.borrow().1)
}

/// Java's `Conditions.registeredNames`: every registered condition
/// name and where it came from (`mod`, `pack`, `item`, joined
/// with `+` when several sources share a name).
pub fn registered_names() -> BTreeMap<String, String> {
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    let merge = |name: &str, source: &str, map: &mut BTreeMap<String, String>| {
        map.entry(name.to_string())
            .and_modify(|held| *held = format!("{held}+{source}"))
            .or_insert_with(|| source.to_string());
    };
    for reg in kinds::CONDITION.list() {
        if let Some(name) = &reg.name {
            merge(name, "mod", &mut map);
        }
    }
    for reg in kinds::PACK_CONDITIONS.list() {
        if let Some(name) = &reg.name {
            merge(name, "pack", &mut map);
        }
    }
    for reg in kinds::ITEM_CONDITIONS.list() {
        if let Some(name) = &reg.name {
            merge(name, "item", &mut map);
        }
    }
    map
}

/// Java's `Conditions.recentAnswers`: the named answers currently
/// memoized.
pub fn recent_answers() -> BTreeMap<String, bool> {
    MEMOS.with(|memos| {
        memos
            .borrow()
            .iter()
            .map(|(name, (_, value))| (name.clone(), *value))
            .collect()
    })
}

// -- Cond ----------------------------------------------------------

/// Java's `Conditions.Cond`: one condition test. This is the value
/// type of `kinds::PACK_CONDITIONS`.
#[derive(Clone, Debug)]
pub struct Cond {
    kind: Rc<CondKind>,
}

#[derive(Debug)]
enum CondKind {
    Never,
    Not(Cond),
    All(Vec<Cond>),
    Any(Vec<Cond>),
    Named(String),
    OwnState(String),
    OwnVariation(Value),
    ExprCond(expr::Program),
    FirstPerson,
    MinecraftHands,
    PlayerFlag(u8),
    PlayerFact {
        kind: u8,
        ids: Vec<String>,
        level: i32,
    },
    Held(ItemSelector, i32),
    Worn(ItemSelector, i32),
    ModLoaded(String),
    After {
        moment: String,
        nanos: i64,
    },
    ItemCondition {
        name: String,
        which: i32,
    },
}

impl Cond {
    fn new(kind: CondKind) -> Cond {
        Cond {
            kind: Rc::new(kind),
        }
    }

    fn never(why: &str) -> Cond {
        note(&format!("{why}, so that condition is false"));
        Cond::new(CondKind::Never)
    }

    /// Java's `Cond.test()`: evaluate against the installed facts.
    pub fn test(&self) -> bool {
        self.test_with(&facts())
    }

    /// [`Cond::test`] against an explicit facts value.
    pub fn test_with(&self, facts: &Facts) -> bool {
        match &*self.kind {
            CondKind::Never => false,
            CondKind::Not(inner) => !inner.test_with(facts),
            CondKind::All(parts) => parts.iter().all(|part| part.test_with(facts)),
            CondKind::Any(parts) => parts.iter().any(|part| part.test_with(facts)),
            CondKind::Named(name) => named(name, facts),
            CondKind::OwnState(name) => facts.own_state.as_ref().is_some_and(|state| state(name)),
            CondKind::OwnVariation(keys) => facts
                .own_variation
                .as_ref()
                .is_some_and(|variation| variation(keys)),
            CondKind::ExprCond(program) => program.test(),
            CondKind::FirstPerson => facts.first_person,
            CondKind::MinecraftHands => facts.minecraft_hands,
            CondKind::PlayerFlag(which) => match which {
                0 => facts.using_hand != 0,
                1 => facts.using_hand == 1,
                2 => facts.using_hand == 2,
                3 => facts.in_lava,
                4 => facts.in_rain,
                5 => facts.wet,
                6 => facts.frozen,
                7 => facts.invisible,
                8 => facts.left_handed,
                _ => facts.screen_open,
            },
            CondKind::PlayerFact { kind, ids, level } => match kind {
                0 => facts.effect_level(&ids[0]) >= *level,
                1 => facts
                    .dimension
                    .as_ref()
                    .is_some_and(|here| ids.iter().any(|id| id.trim() == here)),
                _ => facts
                    .vehicle
                    .as_ref()
                    .is_some_and(|here| ids.iter().any(|id| id.trim() == here)),
            },
            CondKind::Held(selector, hand) => {
                (*hand != 2 && held_matches(selector, facts, 0))
                    || (*hand != 1 && held_matches(selector, facts, 1))
            }
            CondKind::Worn(selector, slot) => {
                if *slot >= 0 {
                    facts
                        .worn
                        .get(*slot as usize)
                        .and_then(|stack| stack.as_ref())
                        .is_some_and(|stack| selector.matches(stack))
                } else {
                    facts
                        .worn
                        .iter()
                        .flatten()
                        .any(|stack| selector.matches(stack))
                }
            }
            CondKind::ModLoaded(id) => facts.mod_loaded(id),
            CondKind::After { moment, nanos } => {
                let last = facts.moment_last(moment);
                last != 0 && facts.now() - last <= *nanos
            }
            CondKind::ItemCondition { name, which } => named_for_hand(name, *which, facts),
        }
    }

    /// Java's `Cond.names(into)`: the registry names this
    /// condition reads (named and item conditions), for
    /// [`reads`].
    pub fn names(&self, into: &mut HashSet<String>) {
        match &*self.kind {
            CondKind::Not(inner) => inner.names(into),
            CondKind::All(parts) | CondKind::Any(parts) => {
                for part in parts {
                    part.names(into);
                }
            }
            CondKind::Named(name) | CondKind::ItemCondition { name, .. } => {
                into.insert(name.clone());
            }
            CondKind::MinecraftHands => {
                into.insert("minecraft_hands".to_string());
            }
            _ => {}
        }
    }
}

fn held_matches(selector: &ItemSelector, facts: &Facts, hand: usize) -> bool {
    facts.held[hand]
        .as_ref()
        .is_some_and(|stack| selector.matches(stack))
}

/// Java's `Conditions.reads(cond, name)`: a missing condition
/// reads nothing.
pub fn reads(cond: Option<&Cond>, name: &str) -> bool {
    let Some(cond) = cond else {
        return false;
    };
    let mut set = HashSet::new();
    cond.names(&mut set);
    set.contains(name)
}

/// Java's named resolution (`named` + `askNamed`) with its 50 ms
/// memo and recursion guard: code conditions first, then pack
/// conditions, then item conditions over the choosing/held stack.
fn named(name: &str, facts: &Facts) -> bool {
    let now = facts.now();
    if let Some((at, value)) = MEMOS.with(|memos| memos.borrow().get(name).copied()) {
        if now - at < KEEP.as_nanos() as i64 {
            return value;
        }
    }
    if DEPTH.with(|depth| depth.get()) >= MAX_DEPTH {
        note(&format!("a condition refers back to itself: {name}"));
        return false;
    }
    DEPTH.with(|depth| depth.set(depth.get() + 1));
    let value = ask_named(name, facts);
    DEPTH.with(|depth| depth.set(depth.get() - 1));
    MEMOS.with(|memos| memos.borrow_mut().insert(name.to_string(), (now, value)));
    value
}

fn ask_named(name: &str, facts: &Facts) -> bool {
    let built_in = api_registry::built_in_mod_support();
    for reg in kinds::CONDITION.list() {
        if reg.name.as_deref() == Some(name) && reg.counts(built_in) {
            if let Some(true) = kind::call(&kinds::CONDITION, &reg, |supplier| supplier()) {
                return true;
            }
        }
    }
    for reg in kinds::PACK_CONDITIONS.list() {
        if reg.name.as_deref() == Some(name) && reg.counts(built_in) {
            if reg.value.test_with(facts) {
                return true;
            }
        }
    }
    let mut any_item = false;
    for reg in kinds::ITEM_CONDITIONS.list() {
        if reg.name.as_deref() == Some(name) {
            any_item = true;
            break;
        }
    }
    if any_item {
        let hand = match choosing_hand() {
            0 => 1,
            other => other,
        };
        let stack = choosing_stack().or_else(|| facts.held[if hand == 1 { 0 } else { 1 }].clone());
        return item_test(name, stack.as_ref(), hand);
    }
    false
}

/// Java's `namedForHand`: an item condition over one hand (0 =
/// either hand).
fn named_for_hand(name: &str, which: i32, facts: &Facts) -> bool {
    if which != 0 {
        let stack = choosing_stack().or_else(|| facts.held[if which == 1 { 0 } else { 1 }].clone());
        item_test(name, stack.as_ref(), which)
    } else if let Some(stack) = choosing_stack() {
        let hand = match choosing_hand() {
            0 => 1,
            other => other,
        };
        item_test(name, Some(&stack), hand)
    } else {
        item_test(name, facts.held[0].as_ref(), 1) || item_test(name, facts.held[1].as_ref(), 2)
    }
}

/// Java's `itemTest`: any counting item-condition registration
/// that accepts the (non-empty) stack. (Java also memoizes per
/// tick/stack; the registrations here are cheap snapshot tests,
/// and the named memo above covers the hot path.)
fn item_test(name: &str, stack: Option<&ItemSnapshot>, hand: i32) -> bool {
    let _ = hand; // Java keys its memo by hand; the tests are hand-free.
    let Some(stack) = stack else {
        return false;
    };
    if stack.is_empty() {
        return false;
    }
    let built_in = api_registry::built_in_mod_support();
    for reg in kinds::ITEM_CONDITIONS.list() {
        if reg.name.as_deref() == Some(name) && reg.counts(built_in) {
            if let Some(true) = kind::call(&kinds::ITEM_CONDITIONS, &reg, |test| test(stack)) {
                return true;
            }
        }
    }
    false
}

/// Java's `itemValueOf`: the first counting item-value
/// registration's non-NaN answer for the stack, or NaN. (Used by
/// the `ItemValues` port; kept here because Java's lives in
/// `Conditions`.)
pub fn item_value_of(name: &str, stack: &ItemSnapshot) -> f64 {
    if stack.is_empty() {
        return f64::NAN;
    }
    let built_in = api_registry::built_in_mod_support();
    for reg in kinds::ITEM_VALUES.list() {
        if reg.name.as_deref() == Some(name) && reg.counts(built_in) {
            if let Some(value) = kind::call(&kinds::ITEM_VALUES, &reg, |read| read(stack)) {
                if !value.is_nan() {
                    return value;
                }
            }
        }
    }
    f64::NAN
}

// -- Text form -----------------------------------------------------

/// Java's `Conditions.handles`: the text uses a form this language
/// owns (`:`, `!`, `=` or `@` appears, or it is a built-in name).
pub fn handles(raw: &str) -> bool {
    raw.chars().any(|c| matches!(c, ':' | '!' | '=' | '@')) || built_in(raw).is_some()
}

/// Java's `Conditions.test(String)`.
pub fn test(raw: &str) -> bool {
    from_text(raw).test()
}

/// Java's `Conditions.test(String)` against explicit facts.
pub fn test_with(raw: &str, facts: &Facts) -> bool {
    from_text(raw).test_with(facts)
}

/// Java's `Conditions.value(name)`.
pub fn value(name: &str) -> bool {
    test(name)
}

/// Java's `Conditions.fromText`: parse (and cache) a text
/// condition.
pub fn from_text(raw: &str) -> Cond {
    if let Some(cond) = TEXTS.with(|texts| texts.borrow().get(raw).cloned()) {
        return cond;
    }
    let cond = parse_text(raw);
    TEXTS.with(|texts| {
        let mut texts = texts.borrow_mut();
        if texts.len() >= TEXT_CACHE_LIMIT {
            texts.clear();
        }
        texts.insert(raw.to_string(), cond.clone());
    });
    cond
}

fn parse_text(raw: &str) -> Cond {
    let mut s = raw.trim();
    let mut negate = false;
    while let Some(rest) = s.strip_prefix('!') {
        negate = !negate;
        s = rest.trim();
    }
    // Java's order: `=` form first, then `@` form, then names.
    let eq = s.find('=');
    let at = s.find('@');
    let cond = if s.is_empty() {
        Cond::never("an empty condition")
    } else if let Some(eq) = eq.filter(|&i| i > 0) {
        inline(&s[..eq].trim().to_lowercase(), s[eq + 1..].trim(), s)
    } else if let Some(at) = at.filter(|&i| i > 0) {
        item_cond(
            &s[..at].trim().to_lowercase(),
            &s[at + 1..].trim().to_lowercase(),
        )
    } else if s.contains(':') {
        let lowered = s.to_lowercase();
        match lowered.strip_prefix("punchy:") {
            Some(rest) => bare(rest),
            None => Cond::new(CondKind::Named(lowered)),
        }
    } else {
        bare(s)
    };
    if negate {
        Cond::new(CondKind::Not(cond))
    } else {
        cond
    }
}

fn bare(name: &str) -> Cond {
    built_in(name).unwrap_or_else(|| Cond::new(CondKind::OwnState(name.to_string())))
}

/// Java's `builtIn`: the bare names with a fixed meaning, or
/// `None`.
pub fn built_in(name: &str) -> Option<Cond> {
    let key = name.trim().to_lowercase().replace('-', "_");
    Some(match key.as_str() {
        "minecraft_hands" => Cond::new(CondKind::MinecraftHands),
        "first_person" => Cond::new(CondKind::FirstPerson),
        "using_item" => Cond::new(CondKind::PlayerFlag(0)),
        "using_main_hand" => Cond::new(CondKind::PlayerFlag(1)),
        "using_off_hand" => Cond::new(CondKind::PlayerFlag(2)),
        "in_lava" => Cond::new(CondKind::PlayerFlag(3)),
        "in_rain" => Cond::new(CondKind::PlayerFlag(4)),
        "wet" => Cond::new(CondKind::PlayerFlag(5)),
        "frozen" => Cond::new(CondKind::PlayerFlag(6)),
        "invisible" => Cond::new(CondKind::PlayerFlag(7)),
        "left_handed" => Cond::new(CondKind::PlayerFlag(8)),
        "screen_open" => Cond::new(CondKind::PlayerFlag(9)),
        _ => return None,
    })
}

fn item_cond(name: &str, hand: &str) -> Cond {
    let which = match hand {
        "main" => 1,
        "off" => 2,
        "any" => 0,
        _ => return Cond::never(&format!("an unknown hand in {name}@{hand}")),
    };
    let name = if name.contains(':') {
        name.to_string()
    } else {
        format!("punchy:{name}")
    };
    Cond::new(CondKind::ItemCondition { name, which })
}

/// Java's `inline`: the `key=value` text forms.
fn inline(key: &str, value: &str, whole: &str) -> Cond {
    match key {
        "held" | "main_hand" | "off_hand" => {
            let hand = match key {
                "main_hand" => 1,
                "off_hand" => 2,
                _ => 0,
            };
            match ItemSelector::of_text(Some(value)) {
                Some(selector) => Cond::new(CondKind::Held(selector, hand)),
                None => Cond::never(&format!("empty selector in {whole}")),
            }
        }
        "worn" | "worn.head" | "worn.chest" | "worn.legs" | "worn.feet" => {
            let slot = if key == "worn" {
                -1
            } else {
                slot_of(&key[5..])
            };
            match ItemSelector::of_text(Some(value)) {
                Some(selector) => Cond::new(CondKind::Worn(selector, slot)),
                None => Cond::never(&format!("empty selector in {whole}")),
            }
        }
        "mod" => Cond::new(CondKind::ModLoaded(value.to_lowercase())),
        "effect" => {
            let (id, level) = match value.rfind('@') {
                Some(at) if at > 0 => match value[at + 1..].trim().parse::<i32>() {
                    Ok(level) => (value[..at].trim().to_lowercase(), level.max(1)),
                    Err(_) => {
                        return Cond::never(&format!(
                            "effect= has no level number after @: {whole}"
                        ));
                    }
                },
                _ => (value.trim().to_lowercase(), 1),
            };
            if id.is_empty() {
                Cond::never(&format!("effect= needs an effect id: {whole}"))
            } else {
                Cond::new(CondKind::PlayerFact {
                    kind: 0,
                    ids: vec![id],
                    level,
                })
            }
        }
        "dimension" | "vehicle" => {
            if value.is_empty() {
                Cond::never(&format!("{key}= needs an id: {whole}"))
            } else {
                Cond::new(CondKind::PlayerFact {
                    kind: if key == "dimension" { 1 } else { 2 },
                    ids: value
                        .to_lowercase()
                        .split('|')
                        .map(str::to_string)
                        .collect(),
                    level: 0,
                })
            }
        }
        "after" => match value.rfind('@') {
            Some(at) if at > 0 => match value[at + 1..].trim().parse::<f64>() {
                Ok(seconds) => Cond::new(CondKind::After {
                    moment: moments::name_of(&value[..at]),
                    nanos: (seconds.max(0.0) * 1.0e9) as i64,
                }),
                Err(_) => Cond::never(&format!("after= has no number of seconds: {whole}")),
            },
            _ => Cond::never(&format!("after= needs <moment>@<seconds>: {whole}")),
        },
        _ => Cond::never(&format!(
            "the form {key}= is not known to this Punchy: {whole}"
        )),
    }
}

fn slot_of(name: &str) -> i32 {
    match name {
        "head" => 0,
        "chest" => 1,
        "legs" => 2,
        "feet" => 3,
        _ => -1,
    }
}

// -- JSON form -----------------------------------------------------

/// Java's `Conditions.fromJson`: a condition from a JSON value —
/// a string (text form), an array (all of), or an object (see the
/// module docs). Never fails: an unreadable condition is a
/// `Never` with a logged reason, as in Java.
pub fn from_json(element: &Value, source: &str) -> Cond {
    match element {
        Value::Null => Cond::never(&format!("no condition in {source}")),
        Value::String(text) => from_text(text),
        Value::Array(array) => all_of(array, source),
        Value::Object(obj) => from_object(obj, source),
        _ => Cond::never(&format!(
            "a condition in {source} is not a name, a list or an object"
        )),
    }
}

fn from_object(obj: &Map<String, Value>, source: &str) -> Cond {
    let mut parts: Vec<Cond> = Vec::new();
    let mut own_keys: Option<Map<String, Value>> = None;
    for (key, value) in obj {
        if OWN_KEYS.contains(&key.as_str()) {
            own_keys
                .get_or_insert_with(Map::new)
                .insert(key.clone(), value.clone());
            continue;
        }
        match key.as_str() {
            "all" => parts.push(match value.as_array() {
                Some(array) => all_of(array, source),
                None => from_json(value, source),
            }),
            "any" => {
                let mut any = Vec::new();
                match value.as_array() {
                    Some(array) => {
                        for entry in array {
                            any.push(from_json(entry, source));
                        }
                    }
                    None => any.push(from_json(value, source)),
                }
                parts.push(Cond::new(CondKind::Any(any)));
            }
            "not" => {
                let inner = match value.as_array() {
                    Some(array) => all_of(array, source),
                    None => from_json(value, source),
                };
                parts.push(Cond::new(CondKind::Not(inner)));
            }
            "states" => {
                for text in selector::strings(Some(value)) {
                    parts.push(from_text(&text));
                }
            }
            "not_states" => {
                for text in selector::strings(Some(value)) {
                    parts.push(Cond::new(CondKind::Not(from_text(&text))));
                }
            }
            "after" => {
                let seconds = obj.get("for").and_then(Value::as_f64).unwrap_or(0.0);
                match value.as_str() {
                    Some(name) => parts.push(Cond::new(CondKind::After {
                        moment: moments::name_of(name),
                        nanos: (seconds.max(0.0) * 1.0e9) as i64,
                    })),
                    None => parts.push(Cond::never(&format!(
                        "after needs a moment name in {source}"
                    ))),
                }
            }
            "for" => {}
            "held" | "main_hand" | "off_hand" => {
                let mut hand = match key.as_str() {
                    "main_hand" => 1,
                    "off_hand" => 2,
                    _ => 0,
                };
                if key == "held" {
                    if let Some(hand_name) = value
                        .as_object()
                        .and_then(|o| o.get("hand"))
                        .and_then(Value::as_str)
                    {
                        hand = match hand_name {
                            "main" => 1,
                            "off" => 2,
                            _ => 0,
                        };
                    }
                }
                match ItemSelector::of(value) {
                    Some(selector) => parts.push(Cond::new(CondKind::Held(selector, hand))),
                    None => {
                        parts.push(Cond::never(&format!("an empty {key} selector in {source}")))
                    }
                }
            }
            "worn" => {
                let slot = value
                    .as_object()
                    .and_then(|o| o.get("slot"))
                    .and_then(Value::as_str)
                    .map(slot_of)
                    .unwrap_or(-1);
                match ItemSelector::of(value) {
                    Some(selector) => parts.push(Cond::new(CondKind::Worn(selector, slot))),
                    None => parts.push(Cond::never(&format!("an empty worn selector in {source}"))),
                }
            }
            "mods" => {
                for text in selector::strings(Some(value)) {
                    parts.push(Cond::new(CondKind::ModLoaded(text.to_lowercase())));
                }
            }
            "expr" => match value.as_str().and_then(expr::compile) {
                Some(program) => parts.push(Cond::new(CondKind::ExprCond(program))),
                None => parts.push(Cond::never(&format!("the expr in {source} cannot be read"))),
            },
            _ => parts.push(Cond::never(&format!(
                "the key {key} is not known to this Punchy (in {source})"
            ))),
        }
    }
    if let Some(keys) = own_keys {
        parts.push(Cond::new(CondKind::OwnVariation(cap_radius(
            Value::Object(keys),
        ))));
    }
    if parts.is_empty() {
        Cond::never(&format!("an empty condition object in {source}"))
    } else if parts.len() == 1 {
        parts.pop().expect("one part")
    } else {
        Cond::new(CondKind::All(parts))
    }
}

fn all_of(array: &[Value], source: &str) -> Cond {
    if array.is_empty() {
        return Cond::never(&format!("an empty condition list in {source}"));
    }
    let parts: Vec<Cond> = array.iter().map(|entry| from_json(entry, source)).collect();
    if parts.len() == 1 {
        parts.into_iter().next().expect("one part")
    } else {
        Cond::new(CondKind::All(parts))
    }
}

/// Java's `Conditions.gate`: the gate condition of a rule entry —
/// its `when`, `held` and `worn` keys combined (all of). `None`
/// when the entry gates on nothing (Java returns null; `Gates`
/// treats that as always-true).
pub fn gate(entry: &Map<String, Value>, source: &str) -> Option<Cond> {
    let mut parts = Vec::new();
    if let Some(when) = entry.get("when") {
        parts.push(from_json(when, source));
    }
    for key in ["held", "worn"] {
        if let Some(value) = entry.get(key) {
            let mut wrapper = Map::new();
            wrapper.insert(key.to_string(), value.clone());
            parts.push(from_object(&wrapper, source));
        }
    }
    match parts.len() {
        0 => None,
        1 => parts.into_iter().next(),
        _ => Some(Cond::new(CondKind::All(parts))),
    }
}

/// Java's `capRadius`: `block_detection` / `biome_detection`
/// radii are capped at 4 (a non-numeric radius is dropped).
fn cap_radius(keys: Value) -> Value {
    let mut keys = keys;
    for name in ["block_detection", "biome_detection"] {
        let capped = match keys.get(name) {
            Some(Value::Object(detection)) if detection.contains_key("radius") => {
                let mut detection = detection.clone();
                match detection.get("radius").and_then(Value::as_i64) {
                    Some(radius) if radius > 4 => {
                        detection.insert("radius".to_string(), Value::from(4));
                    }
                    Some(_) => {}
                    None => {
                        detection.remove("radius");
                    }
                }
                Some(detection)
            }
            _ => None,
        };
        if let (Some(detection), Some(obj)) = (capped, keys.as_object_mut()) {
            obj.insert(name.to_string(), Value::Object(detection));
        }
    }
    keys
}

/// Java's `Selector.strings`, re-exported for this group's
/// callers: a primitive as a one-element list, an array's
/// primitives, anything else empty.
pub fn selector_strings(element: &Value) -> Vec<String> {
    selector::strings(Some(element))
}

/// Full-string glob match (`*` any run, `?` any single
/// character), re-exported from the sibling `selector` module's
/// matcher for this group's callers.
pub fn glob_matches(glob: &str, text: &str) -> bool {
    selector::glob_match(glob, text, false)
}
