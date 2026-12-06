//! Port of `punchy.client.api.Values`: the blended value slot a
//! published variable's current reading lives in.
//!
//! A slot keeps the last two values and the time of the last
//! advance; reads blend between them over 50 ms so a variable that
//! changes once a tick does not step. Java's `System.nanoTime`
//! becomes the monotonic clock in [`now_nanos`]; the `sampling`
//! detour into `Variables::sampled` is preserved through
//! [`Slot::read`], which asks the variables module whether a pack
//! definition still has to be computed for this tick.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use super::variables::{self, Def};

/// Java's `Values.BLEND_NANOS`.
pub const BLEND_NANOS: i64 = 50_000_000;
/// Java's `Values.NEVER_ASKED` (`Long.MIN_VALUE / 2`).
pub const NEVER_ASKED: i64 = -4_611_686_018_427_387_904;

/// The port's monotonic clock, standing in for `System.nanoTime`.
pub fn now_nanos() -> i64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_nanos() as i64
}

/// Java's `Values.Slot`: one variable's blended reading.
pub struct Slot {
    pub name: String,
    curr: Cell<f64>,
    prev: Cell<f64>,
    at: Cell<i64>,
    has_value: Cell<bool>,
    /// How many readers hold this slot (Java's `refs`).
    pub refs: Cell<i32>,
    /// The last tick a reader asked for this slot (Java's
    /// `askedTick`).
    pub asked_tick: Cell<i64>,
    /// The pack definition driving this slot, if any (Java's
    /// `def`).
    pub def: RefCell<Option<Rc<Def>>>,
    /// The last tick this slot was computed on (Java's
    /// `computedTick`).
    pub computed_tick: Cell<i64>,
    /// Re-entrancy guard while a definition computes (Java's
    /// `computing`).
    pub computing: Cell<bool>,
    /// The query feeding this slot, -1 for none (Java's `query`).
    pub query: Cell<i32>,
    /// The effect feeding this slot, if any (Java's `effect`).
    pub effect: Cell<Option<String>>,
}

impl Slot {
    pub fn new(name: String) -> Self {
        Self {
            name,
            curr: Cell::new(0.0),
            prev: Cell::new(0.0),
            at: Cell::new(now_nanos()),
            has_value: Cell::new(false),
            refs: Cell::new(0),
            asked_tick: Cell::new(NEVER_ASKED),
            def: RefCell::new(None),
            computed_tick: Cell::new(i64::MIN),
            computing: Cell::new(false),
            query: Cell::new(-1),
            effect: Cell::new(None),
        }
    }

    /// The pack definition driving this slot (Java's `def` field).
    pub fn def(&self) -> Option<Rc<Def>> {
        self.def.borrow().clone()
    }

    /// Replace the pack definition (Java's `def` assignment in
    /// `Variables.link`).
    pub fn set_def(&self, def: Option<Rc<Def>>) {
        *self.def.borrow_mut() = def;
    }

    pub fn has_value(&self) -> bool {
        self.has_value.get()
    }

    /// Java's `advance`: move to `v` (non-finite becomes 0),
    /// keeping the old value as the blend's start.
    pub fn advance(&self, v: f64, now: i64) {
        let v = finite_or_zero(v);
        self.prev.set(if self.has_value.get() {
            self.curr.get()
        } else {
            v
        });
        self.curr.set(v);
        self.at.set(now);
        self.has_value.set(true);
    }

    /// Java's `jump`: move to `v` with no blend.
    pub fn jump(&self, v: f64) {
        let v = finite_or_zero(v);
        self.prev.set(v);
        self.curr.set(v);
        self.at.set(now_nanos());
        self.has_value.set(true);
    }

    /// Java's `forget`: back to no value.
    pub fn forget(&self) {
        self.prev.set(0.0);
        self.curr.set(0.0);
        self.at.set(now_nanos());
        self.has_value.set(false);
    }

    /// Java's `current`: the latest value, unblended.
    pub fn current(&self) -> f64 {
        self.curr.get()
    }

    /// Java's `blended`: the value blended over 50 ms since the
    /// last advance.
    pub fn blended(&self) -> f64 {
        let elapsed = now_nanos() - self.at.get();
        if elapsed >= BLEND_NANOS {
            self.curr.get()
        } else if elapsed <= 0 {
            self.prev.get()
        } else {
            self.prev.get() + (self.curr.get() - self.prev.get()) * (elapsed as f64 / 5.0e7)
        }
    }

    /// Java's `read`: the sampled value while variables are being
    /// sampled at tick start, the blended value otherwise.
    pub fn read(&self) -> f64 {
        if variables::sampling() {
            variables::sampled(self)
        } else {
            self.blended()
        }
    }
}

/// Java's repeated non-finite guard (`advance` / `jump`): NaN and
/// infinities read as 0.
pub fn finite_or_zero(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}
