//! Port of `punchy.client.api.Kind`: one named, typed registry of
//! API callbacks, kept sorted by priority (highest first), then
//! origin rank (code, data, file), then registration order.
//!
//! Divergences from Java, all forced by the port's shape:
//! - Java's second constructor argument is `tickPath`, which only
//!   picks the budget default (200 µs on tick paths, 50 µs on render
//!   paths). The port's contract names it `multi`; it keeps the
//!   Java meaning and is stored as the budget default.
//! - Java's `put` returns the `Reg`; the port's `put` returns
//!   `bool` (registration happened), with `put_reg` for callers
//!   that need the `Reg` itself.
//! - Java keeps the registrations in a volatile array behind
//!   synchronized methods, readable from any thread. The port is
//!   game-thread only: registrations live in a `RefCell`, and
//!   `Kind` is `Sync` by unsafe impl so the registries in
//!   [`kinds`](super::kinds) can be statics holding `Rc` callbacks.
//! - Java's `drop(Reg, Throwable)` becomes `drop_reg` (no cause)
//!   and `drop_reg_with_cause`; panics in callbacks are caught with
//!   `catch_unwind` at the call sites (see [`call`]) and turned
//!   into drops, as Java's `catch (RuntimeException | LinkageError)`
//!   blocks did.
//! - Java registers every `Kind` in a static `ALL` list from its
//!   constructor. A Rust constructor cannot know its own `'static`
//!   address, so [`kinds::init`](super::kinds::init) registers the
//!   known kinds explicitly; `remove_everywhere` and `resort_all`
//!   work over that list.

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

use super::budget;
use super::diagnostics;
use super::ids;
use super::reg::{ORIGIN_CODE, Reg};

/// Java's `Kind.RENDER_MICROS`: the per-call budget default off the
/// tick path.
pub const RENDER_MICROS: i32 = 50;
/// Java's `Kind.TICK_MICROS`: the per-call budget default on the
/// tick path.
pub const TICK_MICROS: i32 = 200;

/// A type-erased view of one registration, for diagnostics (Java
/// iterates `Kind<?>`/`Reg<?>` directly).
#[derive(Clone, Debug)]
pub struct RegInfo {
    pub id: String,
    pub name: Option<String>,
    pub priority: i32,
    pub origin: i32,
    pub from_rules: bool,
    pub punchys: bool,
    pub slow: bool,
    pub average_micros: f32,
}

/// The type-erased surface `remove_everywhere`, `resort_all` and
/// diagnostics need over every kind, whatever its value type.
pub trait AnyKind {
    fn kind_name(&self) -> &'static str;
    fn default_micros(&self) -> i32;
    fn reg_infos(&self) -> Vec<RegInfo>;
    fn remove_id(&self, id: &str) -> bool;
    fn remove_origin(&self, origin: i32, id_or_null: Option<&str>) -> bool;
    fn resort_dyn(&self);
}

static ALL: Mutex<Vec<&'static (dyn AnyKind + Sync)>> = Mutex::new(Vec::new());

/// Register a kind in the global list (called by
/// [`kinds::init`](super::kinds::init), Java's constructor-time
/// `ALL.add(this)`).
pub fn register_kind(kind: &'static (dyn AnyKind + Sync)) {
    let mut all = ALL.lock().unwrap();
    if !all.iter().any(|known| std::ptr::eq(*known, kind)) {
        all.push(kind);
    }
}

/// Every registered kind, in registration order (Java's `Kind.all`).
pub fn all_kinds() -> Vec<&'static (dyn AnyKind + Sync)> {
    ALL.lock().unwrap().clone()
}

/// Java's `Kind.removeEverywhere`: remove an id (and everything
/// under it) from every kind.
pub fn remove_everywhere(id: &str) -> bool {
    let mut removed = false;
    for kind in all_kinds() {
        removed |= kind.remove_id(id);
    }
    removed
}

/// Java's `Kind.resortAll`.
pub fn resort_all() {
    for kind in all_kinds() {
        kind.resort_dyn();
    }
}

/// One named typed registry (Java's `Kind<T>`).
pub struct Kind<T> {
    pub name: &'static str,
    /// The per-call budget default (Java's `defaultMicros`).
    pub default_micros: i32,
    regs: RefCell<Vec<Reg<T>>>,
    version: Cell<i32>,
    next_seq: Cell<u64>,
}

// Game-thread only (see the module docs): the statics in `kinds`
// hold `Rc` callbacks behind this.
unsafe impl<T> Sync for Kind<T> {}
unsafe impl<T> Send for Kind<T> {}

impl<T> Kind<T> {
    /// Java's `Kind(name, tickPath)`: `multi` is that flag (see the
    /// module docs) — tick-path kinds get the 200 µs budget default,
    /// the rest 50 µs.
    pub const fn new(name: &'static str, multi: bool) -> Self {
        Self {
            name,
            default_micros: if multi { TICK_MICROS } else { RENDER_MICROS },
            regs: RefCell::new(Vec::new()),
            version: Cell::new(0),
            next_seq: Cell::new(0),
        }
    }

    /// Java's `Kind.list`: the registrations in priority order.
    pub fn list(&self) -> Vec<Reg<T>>
    where
        T: Clone,
    {
        self.regs.borrow().clone()
    }

    pub fn is_empty(&self) -> bool {
        self.regs.borrow().is_empty()
    }

    /// The first registration stored under exactly `id`, in
    /// priority order.
    pub fn get(&self, id: &str) -> Option<T>
    where
        T: Clone,
    {
        self.regs
            .borrow()
            .iter()
            .find(|reg| reg.id == id)
            .map(|reg| reg.value.clone())
    }

    /// Java's `Kind.put(id, value)`: register a code callback.
    /// A code registration with the same id and name replaces the
    /// earlier one, keeping its sequence number.
    pub fn put(&self, id: &str, value: T) -> bool {
        self.put_inner(id, None, value, ORIGIN_CODE);
        true
    }

    /// Java's `Kind.put(id, name, value)`.
    pub fn put_named(&self, id: &str, name: Option<&str>, value: T) -> bool {
        self.put_inner(id, name, value, ORIGIN_CODE);
        true
    }

    /// Java's `Kind.putRule`: register a rules/data callback under
    /// an origin (`reg::ORIGIN_FILE` / `reg::ORIGIN_DATA`).
    pub fn put_rule(&self, id: &str, name: Option<&str>, value: T, origin: i32) -> bool {
        self.put_inner(id, name, value, origin);
        true
    }

    /// `put`, returning the stored registration.
    pub fn put_reg(&self, id: &str, name: Option<&str>, value: T) -> Reg<T>
    where
        T: Clone,
    {
        self.put_inner(id, name, value, ORIGIN_CODE);
        self.regs
            .borrow()
            .iter()
            .find(|reg| reg.id == id && reg.origin == ORIGIN_CODE && reg.name.as_deref() == name)
            .expect("put_reg just stored the registration")
            .clone()
    }

    fn put_inner(&self, id: &str, name: Option<&str>, value: T, origin: i32) {
        let mut regs = self.regs.borrow_mut();
        let mut seq = self.next_seq.get();
        self.next_seq.set(seq + 1);
        let mut replace_at: Option<usize> = None;
        if origin == ORIGIN_CODE {
            for (index, reg) in regs.iter().enumerate() {
                if reg.id == id && reg.origin == ORIGIN_CODE && reg.name.as_deref() == name {
                    replace_at = Some(index);
                    seq = reg.seq;
                    break;
                }
            }
        }
        let reg = Reg::new(
            id.to_string(),
            name.map(str::to_string),
            self.name,
            value,
            seq,
            origin,
        );
        match replace_at {
            Some(index) => regs[index] = reg,
            None => regs.push(reg),
        }
        sort_regs(&mut regs);
        self.version.set(self.version.get() + 1);
        drop(regs);
        diagnostics::revived(id, self.name);
    }

    /// Java's `Kind.remove(id)`: remove the id and everything under
    /// it.
    pub fn remove(&self, id: &str) -> bool {
        let mut regs = self.regs.borrow_mut();
        let before = regs.len();
        regs.retain(|reg| !ids::child_of(&reg.id, id));
        if regs.len() == before {
            return false;
        }
        if regs.is_empty() {
            regs.clear();
        } else {
            sort_regs(&mut regs);
        }
        self.version.set(self.version.get() + 1);
        true
    }

    /// Java's `Kind.removeOrigin`.
    pub fn remove_origin(&self, origin: i32, id_or_null: Option<&str>) -> bool {
        let mut regs = self.regs.borrow_mut();
        let before = regs.len();
        regs.retain(|reg| {
            reg.origin != origin || id_or_null.is_some_and(|id| !ids::child_of(&reg.id, id))
        });
        if regs.len() == before {
            return false;
        }
        if !regs.is_empty() {
            sort_regs(&mut regs);
        }
        self.version.set(self.version.get() + 1);
        true
    }

    /// Java's `Kind.resort`: re-sort (priorities may have changed).
    pub fn resort(&self) {
        let mut regs = self.regs.borrow_mut();
        if regs.len() > 1 {
            sort_regs(&mut regs);
            self.version.set(self.version.get() + 1);
        }
    }

    /// Remove every registration without a version-visible fanfare
    /// beyond the usual bump (the port's addition; Java clears kinds
    /// only id by id).
    pub fn clear(&self) {
        let mut regs = self.regs.borrow_mut();
        if !regs.is_empty() {
            regs.clear();
            self.version.set(self.version.get() + 1);
        }
    }

    /// Java's `Kind.version`.
    pub fn version(&self) -> i32 {
        self.version.get()
    }

    /// Java's `Kind.drop(reg, cause)`, without the cause: remove
    /// this exact registration (matched by sequence number) and
    /// record the drop in diagnostics.
    pub fn drop_reg(&self, reg: &Reg<T>) {
        self.drop_inner(reg, None);
    }

    /// `drop_reg` with the failure's first line for diagnostics
    /// (Java's `drop` takes the `Throwable`).
    pub fn drop_reg_with_cause(&self, reg: &Reg<T>, cause: &str) {
        self.drop_inner(reg, Some(cause));
    }

    fn drop_inner(&self, reg: &Reg<T>, cause: Option<&str>) {
        let removed = {
            let mut regs = self.regs.borrow_mut();
            let before = regs.len();
            regs.retain(|known| known.seq != reg.seq || known.id != reg.id);
            let removed = regs.len() != before;
            if removed {
                self.version.set(self.version.get() + 1);
            }
            removed
        };
        if removed {
            log::warn!(
                "Punchy API: a {} registration of {} threw, so Punchy dropped it",
                self.name,
                reg.id
            );
            diagnostics::dropped(&reg.id, self.name, cause.unwrap_or("callback panicked"));
        }
    }
}

impl<T> AnyKind for Kind<T> {
    fn kind_name(&self) -> &'static str {
        self.name
    }

    fn default_micros(&self) -> i32 {
        self.default_micros
    }

    fn reg_infos(&self) -> Vec<RegInfo> {
        self.regs
            .borrow()
            .iter()
            .map(|reg| {
                let stats = reg.stats.borrow();
                RegInfo {
                    id: reg.id.clone(),
                    name: reg.name.clone(),
                    priority: reg.priority,
                    origin: reg.origin,
                    from_rules: reg.from_rules,
                    punchys: reg.punchys,
                    slow: stats.slow,
                    average_micros: stats.average_micros,
                }
            })
            .collect()
    }

    fn remove_id(&self, id: &str) -> bool {
        self.remove(id)
    }

    fn remove_origin(&self, origin: i32, id_or_null: Option<&str>) -> bool {
        Kind::remove_origin(self, origin, id_or_null)
    }

    fn resort_dyn(&self) {
        self.resort();
    }
}

/// Java's `ORDER`: priority descending, then rank ascending, then
/// registration order. Refreshes each registration's cached
/// priority first (Java computes it during the comparison).
fn sort_regs<T>(regs: &mut [Reg<T>]) {
    for reg in regs.iter_mut() {
        reg.priority = ids::priority_of_reg(reg);
    }
    regs.sort_by(|a, b| {
        b.priority
            .cmp(&a.priority)
            .then_with(|| a.rank().cmp(&b.rank()))
            .then_with(|| a.seq.cmp(&b.seq))
    });
}

/// Invoke one registration the way Java's call sites do: skip it
/// while it is busy (re-entrant), time it against the budget, catch
/// a panic and drop the registration. Returns `None` when the
/// callback was skipped or dropped.
pub fn call<T, R>(kind: &Kind<T>, reg: &Reg<T>, f: impl FnOnce(&T) -> R) -> Option<R> {
    if reg.stats.borrow().busy {
        return None;
    }
    reg.stats.borrow_mut().busy = true;
    let started = budget::begin(reg);
    let result = catch_unwind(AssertUnwindSafe(|| f(&reg.value)));
    reg.stats.borrow_mut().busy = false;
    budget::end(reg, started);
    match result {
        Ok(value) => Some(value),
        Err(payload) => {
            kind.drop_reg_with_cause(reg, &panic_line(&*payload));
            None
        }
    }
}

/// The first line of a caught panic's message, for diagnostics
/// (Java's `Diagnostics.firstLine(Throwable)`).
pub fn panic_line(payload: &(dyn std::any::Any + Send)) -> String {
    let text = if let Some(text) = payload.downcast_ref::<&str>() {
        text.to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "callback panicked".to_string()
    };
    text.lines().next().unwrap_or("").to_string()
}
