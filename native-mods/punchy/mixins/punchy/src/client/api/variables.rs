//! Port of `punchy.client.api.Variables`: published variables —
//! values mods supply as suppliers (`ApiV3.variable`), mods push
//! (`ApiV3.setVariable`), and packs define in rule files
//! (`Variables.Def`, the `PACK_VARIABLES` registry's value type)
//! — unified into the blended `Values::Slot`s the expression and
//! condition languages read through [`variable_value`].
//!
//! Behaviour notes (all Java's): names are lower-cased; a mod
//! variable and a pack variable of the same name prefer the mod's
//! (the mod index is consulted first, and a pack slot linked to a
//! name a mod also publishes is not pack-computed). Among mods,
//! the *latest* registration wins (the index sorts by descending
//! sequence and warns once per contested name). Pack definitions
//! compute at tick start only when wanted (read within the last
//! 40 ticks or held by a reader): `expr` definitions evaluate
//! their program, optionally smoothed; `count` definitions only
//! decay back to 0 after `reset` seconds without their moment;
//! `add` definitions decay linearly; `set` definitions only move
//! on their moment. Moments feed `count` / `add` / `set`
//! definitions through [`on_moment`].
//!
//! Seams and divergences: Java's per-registration budget/drop
//! handling (`Budget`, `Kind.drop`) is the core registry group's;
//! a supplier that panics is treated as NaN here (Java drops the
//! registration and returns NaN — the drop itself is the core
//! group's `Kind::drop`). The game tick is a seam: the glue sets
//! it with [`set_tick`] each tick (Java reads `Engine.tick()`).
//! The `Queries` sampling Java runs inside `tickStart` is the
//! queries group's; [`tick_start`] calls it through
//! `super::queries` with the same shape Java uses.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::conditions;
use super::expr::Program;
use super::reg::Reg;
use super::values::{self, Slot};
use super::{kinds, queries};

/// Java's `Variables.Def` kind constants.
pub const KIND_EXPR: i32 = 0;
pub const KIND_COUNT: i32 = 1;
pub const KIND_ADD: i32 = 2;
pub const KIND_SET: i32 = 3;

/// Java's `Variables.Def`: one pack-defined variable. The
/// `PACK_VARIABLES` registry's value type.
///
/// The mutable bookkeeping fields (`last_*`) are cells: a
/// definition is shared through the registry while its slot
/// computes against it, as Java's plain fields are shared.
#[derive(Clone)]
pub struct Def {
    pub name: String,
    pub kind: i32,
    /// The compiled expression (`expr` definitions).
    pub program: Option<Rc<Program>>,
    pub smooth: f64,
    pub min: f64,
    pub max: f64,
    /// The moment name feeding a count/add/set definition.
    pub moment: Option<String>,
    pub reset: f64,
    pub wrap: bool,
    pub decay: f64,
    /// Take the moment's value instead of `amount`.
    pub use_value: bool,
    pub amount: f64,
    pub last_nanos: Cell<i64>,
    pub last_tick: Cell<i64>,
    pub last_moment_nanos: Cell<i64>,
}

impl Def {
    /// Java's `Def(name, kind)`: NaN min/max (unset), amount 1.
    pub fn new(name: String, kind: i32) -> Self {
        Self {
            name,
            kind,
            program: None,
            smooth: 0.0,
            min: f64::NAN,
            max: f64::NAN,
            moment: None,
            reset: 0.0,
            wrap: false,
            decay: 0.0,
            use_value: false,
            amount: 1.0,
            last_nanos: Cell::new(0),
            last_tick: Cell::new(0),
            last_moment_nanos: Cell::new(0),
        }
    }
}

/// A variable supplier (Java's `DoubleSupplier`): the
/// `VARIABLES` registry's value type.
pub type Supplier = super::kinds::DoubleSupplier;

/// Java's `Variables.Pushed`: a supplier holding a value a mod
/// pushed with `setVariable`.
pub struct Pushed {
    pub value: Cell<f64>,
}

impl Pushed {
    pub fn supplier(self: &Rc<Self>) -> Supplier {
        let held = self.clone();
        Rc::new(move || held.value.get())
    }
}

#[derive(Default)]
struct Index {
    a: i32,
    b: i32,
    /// Name -> mod registrations, latest first.
    mods: HashMap<String, Vec<Reg<Supplier>>>,
    /// Name -> pack definition (first registration wins).
    packs: HashMap<String, Rc<Def>>,
}

thread_local! {
    static SLOTS: RefCell<HashMap<String, Rc<Slot>>> = RefCell::new(HashMap::new());
    static NOTED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static SAMPLING: Cell<bool> = const { Cell::new(false) };
    static TICK: Cell<i64> = const { Cell::new(0) };
    static INDEX: RefCell<Index> = RefCell::new(Index { a: -1, b: -1, ..Index::default() });
    static PUSHED: RefCell<HashMap<(String, String), Rc<Pushed>>> =
        RefCell::new(HashMap::new());
}

/// The glue's tick seam (Java's `Engine.tick()`).
pub fn set_tick(tick: i64) {
    TICK.with(|held| held.set(tick));
}

/// The current tick, as last set by the glue.
pub fn tick() -> i64 {
    TICK.with(|held| held.get())
}

/// Java's `Variables.sampling` flag.
pub fn sampling() -> bool {
    SAMPLING.with(|flag| flag.get())
}

/// Java's `slotFor`: the slot for a name (lower-cased), created
/// on demand, with its reader count bumped.
pub fn slot_for(name: &str) -> Rc<Slot> {
    let name = name.to_lowercase();
    let slot = SLOTS.with(|slots| {
        slots
            .borrow_mut()
            .entry(name.clone())
            .or_insert_with(|| Rc::new(Slot::new(name.clone())))
            .clone()
    });
    slot.refs.set(slot.refs.get() + 1);
    slot
}

fn slot_peek(name: &str) -> Option<Rc<Slot>> {
    SLOTS.with(|slots| slots.borrow().get(name).cloned())
}

/// Java's `variable` (`ApiV3.variable`): publish a supplier under
/// the caller's own name for `name`.
pub fn variable(id: &str, name: &str, value: Supplier) {
    if super::api_registry::accepted(id) {
        // Java's ownName throws on an empty name; the port's
        // returns a Result, and a bad name registers nothing.
        if let Ok(own) = conditions::own_name(id, name) {
            kinds::VARIABLES.put_named(id, Some(&own), value);
        }
    }
}

/// Java's `setVariable` (`ApiV3.setVariable`): push a value,
/// updating the existing pushed supplier for `(id, own name)` or
/// registering a new one.
pub fn set_variable(id: &str, name: &str, value: f64) {
    if !super::api_registry::accepted(id) {
        return;
    }
    let Ok(own) = conditions::own_name(id, name) else {
        return;
    };
    let key = (id.to_string(), own.clone());
    let existing = PUSHED.with(|pushed| pushed.borrow().get(&key).cloned());
    if let Some(pushed) = existing {
        pushed.value.set(value);
        return;
    }
    let pushed = Rc::new(Pushed {
        value: Cell::new(value),
    });
    PUSHED.with(|map| map.borrow_mut().insert(key, pushed.clone()));
    kinds::VARIABLES.put_named(id, Some(&own), pushed.supplier());
}

/// Java's `variableValue` (`ApiV3.variableValue`): the current
/// value of a variable, or NaN when nobody publishes it. A mod
/// supplier is asked directly when the slot has no value yet;
/// pushed values answer immediately; a pack-only name answers
/// its slot's current value.
pub fn variable_value(name: Option<&str>) -> f64 {
    let Some(name) = name else {
        return f64::NAN;
    };
    let name = name.trim().to_lowercase();
    let (mods, has_pack) = {
        let index = index();
        (
            index.mods.get(&name).cloned(),
            index.packs.contains_key(&name),
        )
    };
    if mods.is_none() && !has_pack {
        return f64::NAN;
    }
    let slot = match slot_peek(&name) {
        Some(slot) => slot,
        None => {
            let slot = Rc::new(Slot::new(name.clone()));
            SLOTS.with(|slots| {
                slots
                    .borrow_mut()
                    .entry(name.clone())
                    .or_insert_with(|| slot.clone());
            });
            link();
            slot_peek(&name).expect("slot just inserted")
        }
    };
    if !reading_itself(&mods) {
        slot.asked_tick.set(tick());
    }
    match &mods {
        Some(list) => {
            let punchys_on = super::api_registry::built_in_mod_support();
            for reg in list {
                if reg.counts(punchys_on) {
                    if let Some(pushed) = pushed_of(reg) {
                        return finite(pushed.value.get());
                    }
                    if slot.has_value() {
                        return slot.current();
                    }
                    let asked = ask(reg);
                    if !asked.is_nan() {
                        return finite(asked);
                    }
                }
            }
            if has_pack { slot.current() } else { 0.0 }
        }
        None => slot.current(),
    }
}

fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

fn reading_itself(mods: &Option<Vec<Reg<Supplier>>>) -> bool {
    match mods {
        Some(list) => list.iter().any(|reg| reg.stats.borrow().busy),
        None => false,
    }
}

/// The pushed value behind a registration, if it is one: a
/// registration whose (id, name) a `setVariable` call pushed.
/// (Java checks `reg.value instanceof Pushed`; the port's pushed
/// suppliers are closures, so the pushed map itself is the
/// record.)
fn pushed_of(reg: &Reg<Supplier>) -> Option<Rc<Pushed>> {
    let name = reg.name.as_ref()?;
    PUSHED.with(|pushed| {
        pushed
            .borrow()
            .get(&(reg.id.clone(), name.clone()))
            .cloned()
    })
}

/// Java's `ask`: call a registration's supplier once, guarding
/// re-entry; NaN when busy or when the supplier fails. The
/// budget/busy/drop handling is the core group's `kind::call`,
/// exactly Java's `Budget` + `Kind.drop` pairing.
fn ask(reg: &Reg<Supplier>) -> f64 {
    super::kind::call(&kinds::VARIABLES, reg, |supplier| supplier()).unwrap_or(f64::NAN)
}

/// Java's `index`: the name index over both registries, rebuilt
/// when either registry's version moves.
fn index() -> Rc<IndexSnapshot> {
    let a = kinds::VARIABLES.version();
    let b = kinds::PACK_VARIABLES.version();
    let fresh = INDEX.with(|index| index.borrow().a == a && index.borrow().b == b);
    if !fresh {
        let mut built = Index {
            a,
            b,
            ..Index::default()
        };
        for reg in kinds::VARIABLES.list() {
            if let Some(name) = reg.name.clone() {
                built.mods.entry(name).or_default().push(reg.clone());
            }
        }
        for list in built.mods.values_mut() {
            list.sort_by_key(|reg| std::cmp::Reverse(reg.seq));
        }
        let mut noted: Vec<(String, String, String)> = Vec::new();
        for (name, list) in &built.mods {
            if list.len() > 1 && list[0].id != list[1].id {
                noted.push((name.clone(), list[1].id.clone(), list[0].id.clone()));
            }
        }
        for reg in kinds::PACK_VARIABLES.list() {
            if let Some(name) = reg.name.clone() {
                built
                    .packs
                    .entry(name)
                    .or_insert_with(|| Rc::new(reg.value.clone()));
            }
        }
        INDEX.with(|index| *index.borrow_mut() = built);
        for (name, earlier, later) in noted {
            let fresh_note = NOTED.with(|noted| {
                let mut noted = noted.borrow_mut();
                noted.len() < 200 && noted.insert(name.clone())
            });
            if fresh_note {
                log::warn!(
                    "Punchy API: {earlier} and {later} both publish the variable \
                     {name}; the later one's value is used"
                );
            }
        }
        link();
    }
    snapshot_index()
}

struct IndexSnapshot {
    mods: HashMap<String, Vec<Reg<Supplier>>>,
    packs: HashMap<String, Rc<Def>>,
}

fn snapshot_index() -> Rc<IndexSnapshot> {
    INDEX.with(|index| {
        let index = index.borrow();
        Rc::new(IndexSnapshot {
            mods: index.mods.clone(),
            packs: index.packs.clone(),
        })
    })
}

/// Java's `link`: create slots for pack names and (re)bind every
/// slot's definition; a slot whose name nobody publishes any more
/// jumps to 0.
fn link() {
    let snapshot = snapshot_index();
    for name in snapshot.packs.keys() {
        SLOTS.with(|slots| {
            slots
                .borrow_mut()
                .entry(name.clone())
                .or_insert_with(|| Rc::new(Slot::new(name.clone())));
        });
    }
    let slots: Vec<Rc<Slot>> = SLOTS.with(|slots| slots.borrow().values().cloned().collect());
    for slot in slots {
        let def = snapshot.packs.get(&slot.name).cloned();
        let changed = !same_def(&slot.def(), &def);
        if changed {
            slot.set_def(def.clone());
            slot.computed_tick.set(i64::MIN);
        }
        if def.is_none() && !snapshot.mods.contains_key(&slot.name) && slot.has_value() {
            slot.jump(0.0);
        }
    }
}

fn same_def(a: &Option<Rc<Def>>, b: &Option<Rc<Def>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

/// Java's `wanted`: a slot is computed when a reader holds it or
/// it was asked within the last 40 ticks.
fn wanted(slot: &Slot) -> bool {
    slot.refs.get() > 0 || tick() - slot.asked_tick.get() < 40
}

/// Java's `tickStart`: sample every wanted slot for the new tick.
pub fn tick_start() {
    let now = values::now_nanos();
    if SLOTS.with(|slots| slots.borrow().is_empty())
        && kinds::PACK_VARIABLES.is_empty()
        && !queries::any_wanted(tick())
    {
        return;
    }
    let snapshot = index();
    SAMPLING.with(|flag| flag.set(true));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        queries::sample(now, tick());
        let punchys_on = super::api_registry::built_in_mod_support();
        let slots: Vec<Rc<Slot>> = SLOTS.with(|slots| slots.borrow().values().cloned().collect());
        for slot in &slots {
            if !wanted(slot) {
                continue;
            }
            if let Some(list) = snapshot.mods.get(&slot.name) {
                let mut value = f64::NAN;
                for reg in list {
                    if !reg.counts(punchys_on) {
                        continue;
                    }
                    value = ask(reg);
                    if !value.is_nan() {
                        break;
                    }
                }
                slot.advance(if value.is_nan() { 0.0 } else { value }, now);
                slot.computed_tick.set(tick());
            }
        }
        for slot in &slots {
            if slot.def().is_some()
                && wanted(slot)
                && slot.computed_tick.get() != tick()
                && !snapshot.mods.contains_key(&slot.name)
            {
                compute(slot, now);
            }
        }
    }));
    SAMPLING.with(|flag| flag.set(false));
    let _ = outcome;
}

/// Java's `sampled`: the value a slot read returns while
/// sampling, computing its pack definition first when stale.
pub fn sampled(slot: &Slot) -> f64 {
    let stale = slot.def().is_some() && slot.computed_tick.get() != tick();
    if stale && !index().mods.contains_key(&slot.name) {
        if slot.computing.get() {
            let fresh =
                NOTED.with(|noted| noted.borrow_mut().insert(format!("cycle {}", slot.name)));
            if fresh {
                log::warn!(
                    "Punchy: the variable {} reads itself, so it reads 0 there",
                    slot.name
                );
            }
            return 0.0;
        }
        // The slot is behind an Rc in the map; compute through a
        // fresh lookup so the borrow matches Java's direct call.
        if let Some(held) = slot_peek(&slot.name) {
            compute(&held, values::now_nanos());
        }
    }
    slot.current()
}

/// Java's `compute`: advance one pack-defined slot for this tick.
fn compute(slot: &Slot, now: i64) {
    let Some(def) = slot.def() else { return };
    slot.computing.set(true);
    let dt = if def.last_nanos.get() == 0 {
        0.05
    } else {
        ((now - def.last_nanos.get()) as f64 / 1.0e9).min(0.5)
    };
    let skipped = if def.last_tick.get() == 0 {
        0
    } else {
        (tick() - def.last_tick.get() - 1).max(0)
    };
    let stale = skipped > 2;
    def.last_nanos.set(now);
    def.last_tick.set(tick());
    let mut value = slot.current();
    match def.kind {
        KIND_EXPR => {
            let evaluated = def
                .program
                .as_ref()
                .map(|program| program.eval(0.0))
                .unwrap_or(0.0);
            value = evaluated;
            if def.smooth > 0.0 && slot.has_value() && !stale {
                let step = 1.0 - (-dt / def.smooth).exp();
                value = slot.current() + (evaluated - slot.current()) * step;
            }
        }
        KIND_COUNT => {
            if def.reset > 0.0
                && value != 0.0
                && (now - def.last_moment_nanos.get()) as f64 / 1.0e9 > def.reset
            {
                value = 0.0;
            }
        }
        KIND_ADD => {
            if def.decay > 0.0 {
                value = (value - def.decay * (dt + skipped as f64 * 0.05)).max(0.0);
            }
        }
        _ => {}
    }
    let value = limit(&def, value);
    slot.advance(value, now);
    slot.computing.set(false);
    slot.computed_tick.set(tick());
}

/// Java's `limit`: clamp to the definition's min/max when set.
fn limit(def: &Def, v: f64) -> f64 {
    let mut v = v;
    if !def.min.is_nan() {
        v = v.max(def.min);
    }
    if !def.max.is_nan() {
        v = v.min(def.max);
    }
    v
}

/// Java's `onMoment`: feed a moment to every pack definition
/// listening for it.
pub fn on_moment(name: &str, value: f64) {
    if kinds::PACK_VARIABLES.is_empty() {
        return;
    }
    let snapshot = index();
    let now = values::now_nanos();
    for (key, def) in &snapshot.packs {
        if def.kind == KIND_EXPR {
            continue;
        }
        if def.moment.as_deref() != Some(name) {
            continue;
        }
        let Some(slot) = slot_peek(key) else { continue };
        let mut current = slot.current();
        match def.kind {
            KIND_COUNT => {
                let mut next = current + 1.0;
                if !def.max.is_nan() && next > def.max {
                    next = if def.wrap { 1.0 } else { def.max };
                }
                current = next;
                def.last_moment_nanos.set(now);
            }
            KIND_ADD => {
                current += if def.use_value { value } else { def.amount };
            }
            _ => {
                current = if def.use_value { value } else { def.amount };
            }
        }
        slot.jump(limit(def, current));
        slot.computed_tick.set(tick());
    }
}

/// Java's `resetCounters`: zero every non-expr pack variable.
pub fn reset_counters() {
    if kinds::PACK_VARIABLES.is_empty() {
        return;
    }
    let snapshot = index();
    for (key, def) in &snapshot.packs {
        if def.kind != KIND_EXPR {
            if let Some(slot) = slot_peek(key) {
                slot.jump(0.0);
            }
            def.last_moment_nanos.set(0);
        }
    }
}

/// Java's `worldLeft`.
pub fn world_left() {
    reset_counters();
    queries::off();
}

/// Java's `readings`: name -> "value (mod|pack|nobody publishes
/// it[, read by N])" for diagnostics.
pub fn readings() -> Vec<(String, String)> {
    let snapshot = index();
    let mut out: Vec<(String, String)> = SLOTS.with(|slots| {
        slots
            .borrow()
            .iter()
            .filter(|(name, slot)| {
                snapshot.mods.contains_key(*name)
                    || snapshot.packs.contains_key(*name)
                    || slot.refs.get() > 0
            })
            .map(|(name, slot)| {
                let source = if snapshot.mods.contains_key(name) {
                    "mod"
                } else if snapshot.packs.contains_key(name) {
                    "pack"
                } else {
                    "nobody publishes it"
                };
                let readers = if slot.refs.get() > 0 {
                    format!(", read by {}", slot.refs.get())
                } else {
                    String::new()
                };
                (
                    name.clone(),
                    format!("{:.4} ({source}{readers})", slot.current()),
                )
            })
            .collect()
    });
    out.sort();
    out
}

/// Java's `clear`.
pub fn clear() {
    SLOTS.with(|slots| slots.borrow_mut().clear());
    NOTED.with(|noted| noted.borrow_mut().clear());
    PUSHED.with(|pushed| pushed.borrow_mut().clear());
    SAMPLING.with(|flag| flag.set(false));
    INDEX.with(|index| {
        *index.borrow_mut() = Index {
            a: -1,
            b: -1,
            ..Index::default()
        }
    });
}
