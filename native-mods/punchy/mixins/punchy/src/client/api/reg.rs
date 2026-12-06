//! Port of `punchy.client.api.Reg`: one registration in a
//! [`Kind`](super::kind::Kind) — an id, the callback value, and the
//! bookkeeping the budget/diagnostics paths keep per registration.
//!
//! Divergences from Java: Java's `Reg` is package-private and holds
//! a back-reference to its `Kind`; here `kind_name` carries the
//! kind's name instead (the port's kinds are statics, not values a
//! registration can own a reference to). Java computes `priority()`
//! on demand through `Ids`; the port caches it in the `priority`
//! field, refreshed by the owning kind whenever it (re)sorts. The
//! mutable call/timing counters live behind an `Rc<RefCell<..>>`
//! (`stats`) so the clones [`Kind::list`](super::kind::Kind::list)
//! hands out share one set of counters, as Java's single object did.

use std::cell::RefCell;
use std::rc::Rc;

use super::ids;

/// Java's `Reg.CODE`: registered from code (the public API).
pub const ORIGIN_CODE: i32 = 0;
/// Java's `Reg.FILE`: registered from a rules file.
pub const ORIGIN_FILE: i32 = 1;
/// Java's `Reg.DATA`: registered from pack data.
pub const ORIGIN_DATA: i32 = 2;

/// The mutable per-registration counters (Java's `calls`, `timed`,
/// `timedNanos`, `windowStart`, `averageMicros`, `slow`, `busy`).
#[derive(Clone, Debug, Default)]
pub struct RegStats {
    pub calls: i32,
    pub timed: i32,
    pub timed_nanos: i64,
    pub window_start: i64,
    pub average_micros: f32,
    pub slow: bool,
    pub busy: bool,
}

/// One registration (Java's `Reg<T>`).
#[derive(Clone)]
pub struct Reg<T> {
    pub id: String,
    /// Cached priority (Java's `Ids.priority(reg)`), refreshed on
    /// every sort of the owning kind.
    pub priority: i32,
    pub value: T,
    /// The registration's sub-name, when it has one (Java's `name`,
    /// nullable).
    pub name: Option<String>,
    /// The owning kind's name (Java's `kind.name`).
    pub kind_name: &'static str,
    /// Registration order within the kind (Java's `seq`).
    pub seq: u64,
    /// One of the `ORIGIN_*` constants.
    pub origin: i32,
    /// Java's `fromRules`: `origin != CODE`.
    pub from_rules: bool,
    /// Java's `punchys`: the id starts with `punchy/`.
    pub punchys: bool,
    /// The shared mutable counters.
    pub stats: Rc<RefCell<RegStats>>,
}

impl<T> Reg<T> {
    pub(crate) fn new(
        id: String,
        name: Option<String>,
        kind_name: &'static str,
        value: T,
        seq: u64,
        origin: i32,
    ) -> Self {
        let from_rules = origin != ORIGIN_CODE;
        let punchys = id.starts_with("punchy/");
        let priority = ids::priority_of(&id, from_rules);
        Self {
            id,
            priority,
            value,
            name,
            kind_name,
            seq,
            origin,
            from_rules,
            punchys,
            stats: Rc::new(RefCell::new(RegStats::default())),
        }
    }

    /// Java's `counts`: whether this registration currently counts
    /// (is live) under the built-in-mod-support flag.
    pub fn counts(&self, punchys_on: bool) -> bool {
        ids::counts_reg(self, punchys_on)
    }

    /// Java's `rank`: code registrations first, then data, then
    /// files.
    pub fn rank(&self) -> i32 {
        if self.origin == ORIGIN_CODE {
            0
        } else if self.origin == ORIGIN_DATA {
            1
        } else {
            2
        }
    }
}
