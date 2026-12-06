//! Port of `punchy.client.api.CameraKicks`: camera kicks — short
//! turn/move impulses fired by moments (registered
//! `camera kick rule`s, or a moment binding's inline spec). Live
//! impulses sit in a 32-slot ring; each frame the renderer samples
//! the sum of the still-running impulses, eased out over their
//! lifetimes and clamped to ±30° of turn and ±0.5 blocks of move.
//!
//! Divergences: Java's methods were `synchronized` on the class;
//! the port's pool is thread-local (the game thread owns it), so
//! no locking is needed. Java drew the per-axis random spread from
//! `ThreadLocalRandom`; the port draws from a small xorshift
//! seeded from the clock, the same pattern Stage 6 used for the
//! clip-sound pitch draw. `Rule` is the `CAMERA_KICKS` registry's
//! value type, as in Java.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::gates::Gates;
use crate::client::animation::key_easing;
use crate::client::api::kinds;

/// Java's pool size (`POOL`).
const POOL: usize = 32;
/// Java's `MAX_DEGREES` / `MAX_BLOCKS`: the sample clamps.
const MAX_DEGREES: f32 = 30.0;
const MAX_BLOCKS: f32 = 0.5;

/// Java's `CameraKicks.Rule`: one registered camera kick rule —
/// fire `spec` when the moment `on` fires with a value inside
/// `[min, max]` while `gates` holds. This is the value type of
/// the `kinds::CAMERA_KICKS` registry.
#[derive(Clone, Debug)]
pub struct Rule {
    pub on: String,
    pub min: f64,
    pub max: f64,
    pub spec: Spec,
    pub gates: Gates,
}

/// Java's `CameraKicks.Spec`: one kick's shape — turn/move
/// vectors (degrees / blocks), a per-axis random spread added to
/// the turn at fire time, a lifetime, an easing curve and a scale
/// (optionally multiplied by the moment's absolute value).
#[derive(Clone, Debug)]
pub struct Spec {
    pub turn: [f32; 3],
    pub move_: [f32; 3],
    pub random: [f32; 3],
    pub seconds: f32,
    /// A `key_easing` curve index (Java stored `KeyEasing`'s id).
    pub curve: i32,
    pub scale: f32,
    pub scale_by_value: bool,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            turn: [0.0; 3],
            move_: [0.0; 3],
            random: [0.0; 3],
            seconds: 0.2,
            curve: key_easing::named("easeOutCubic"),
            scale: 1.0,
            scale_by_value: false,
        }
    }
}

impl Spec {
    /// Java's `Spec.parse`: read a spec from a JSON object
    /// (`turn` / `move` / `random` 3-arrays, `seconds` clamped to
    /// [0.02, 5], `easing` a curve name, `scale`,
    /// `scale_by_value`). `None` — with Java's warning — when the
    /// value is not an object.
    pub fn parse(spec: &Value, source: &str) -> Option<Spec> {
        let Some(obj) = spec.as_object() else {
            log::warn!("Punchy: a camera kick in {source} is not an object, so it was skipped");
            return None;
        };
        let mut out = Spec::default();
        read3(obj.get("turn"), &mut out.turn);
        read3(obj.get("move"), &mut out.move_);
        read3(obj.get("random"), &mut out.random);
        if let Some(seconds) = obj.get("seconds").and_then(Value::as_f64) {
            out.seconds = (seconds as f32).clamp(0.02, 5.0);
        }
        if let Some(name) = obj.get("easing").and_then(Value::as_str) {
            let curve = key_easing::named(name);
            if curve >= 0 {
                out.curve = curve;
            }
        }
        if let Some(scale) = obj.get("scale").and_then(Value::as_f64) {
            out.scale = scale as f32;
        }
        if let Some(by_value) = obj.get("scale_by_value").and_then(Value::as_bool) {
            out.scale_by_value = by_value;
        }
        Some(out)
    }

    /// Java's `Spec.isEmpty`: no turn, move or spread at all.
    pub fn is_empty(&self) -> bool {
        self.turn.iter().all(|v| *v == 0.0)
            && self.move_.iter().all(|v| *v == 0.0)
            && self.random.iter().all(|v| *v == 0.0)
    }
}

/// Java's `Spec.read`: the first three numbers of a JSON array
/// into `into` (unreadable entries stay 0).
fn read3(value: Option<&Value>, into: &mut [f32; 3]) {
    let Some(array) = value.and_then(Value::as_array) else {
        return;
    };
    for (i, slot) in into.iter_mut().enumerate() {
        if let Some(n) = array.get(i).and_then(Value::as_f64) {
            *slot = n as f32;
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Impulse {
    start: Instant,
    seconds: f32,
    curve: i32,
    turn: [f32; 3],
    move_: [f32; 3],
}

struct Pool {
    impulses: [Option<Impulse>; POOL],
    next: usize,
    rng: u64,
}

thread_local! {
    static POOL_STATE: RefCell<Pool> = RefCell::new(Pool {
        impulses: [None; POOL],
        next: 0,
        rng: 0,
    });
}

/// A uniform draw in [-spread, spread] from the pool's xorshift
/// (Java's `ThreadLocalRandom.nextDouble(-r, r)`).
fn spread(pool: &mut Pool, amount: f32) -> f32 {
    if amount == 0.0 {
        return 0.0;
    }
    if pool.rng == 0 {
        pool.rng = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| (d.as_nanos() as u64) ^ 0x9E37_79B9_7F4A_7C15)
            .unwrap_or(0x2545_F491_4F6C_DD1D)
            | 1;
    }
    let mut x = pool.rng;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    pool.rng = x;
    let unit = ((x >> 40) as f64) / ((1u64 << 24) as f64);
    ((unit * 2.0 - 1.0) as f32) * amount
}

/// Java's `CameraKicks.binds`: any registered rule listens to
/// this moment name.
pub fn binds(moment: &str) -> bool {
    kinds::CAMERA_KICKS
        .list()
        .iter()
        .any(|reg| reg.value.on == moment)
}

/// Java's `CameraKicks.onMoment`: fire every rule bound to this
/// moment whose value range and gates accept `value`.
pub fn on_moment(name: &str, value: f64) {
    if kinds::CAMERA_KICKS.is_empty() {
        return;
    }
    // Gates are stateful (cached conditions); collect first so a
    // gate evaluation never runs while the pool is borrowed.
    let specs: Vec<Spec> = kinds::CAMERA_KICKS
        .list()
        .iter()
        .filter(|reg| {
            reg.value.on == name
                && value >= reg.value.min
                && value <= reg.value.max
                && reg.value.gates.holds()
        })
        .map(|reg| reg.value.spec.clone())
        .collect();
    for spec in specs {
        start(&spec, value);
    }
}

/// Java's `CameraKicks.fire`: fire an inline spec from a moment
/// binding.
pub fn fire(spec: &Value, value: f64) {
    if let Some(spec) = Spec::parse(spec, "a moment binding") {
        start(&spec, value);
    }
}

/// Java's `start`: push one impulse onto the ring.
fn start(spec: &Spec, value: f64) {
    if spec.is_empty() {
        return;
    }
    let f = spec.scale
        * if spec.scale_by_value {
            value.abs() as f32
        } else {
            1.0
        };
    POOL_STATE.with(|pool| {
        let mut pool = pool.borrow_mut();
        let mut impulse = Impulse {
            start: Instant::now(),
            seconds: spec.seconds,
            curve: spec.curve,
            turn: [0.0; 3],
            move_: [0.0; 3],
        };
        for i in 0..3 {
            impulse.turn[i] = (spec.turn[i] + spread(&mut pool, spec.random[i])) * f;
            impulse.move_[i] = spec.move_[i] * f;
        }
        let slot = pool.next;
        pool.impulses[slot] = Some(impulse);
        pool.next = (slot + 1) % POOL;
    });
}

/// Java's `CameraKicks.active`: any impulse still running.
pub fn active() -> bool {
    let now = Instant::now();
    POOL_STATE.with(|pool| {
        pool.borrow()
            .impulses
            .iter()
            .flatten()
            .any(|impulse| now.duration_since(impulse.start).as_secs_f32() < impulse.seconds)
    })
}

/// Java's `CameraKicks.sample`: write the summed kick into
/// `out` ([turn xyz, move xyz]) and return true when any impulse
/// is live; expired impulses are retired. All-zero + false when
/// nothing is live.
pub fn sample(out: &mut [f32; 6]) -> bool {
    let now = Instant::now();
    *out = [0.0; 6];
    let mut any = false;
    POOL_STATE.with(|pool| {
        let mut pool = pool.borrow_mut();
        for slot in pool.impulses.iter_mut() {
            let Some(impulse) = *slot else { continue };
            let elapsed = now.duration_since(impulse.start).as_secs_f32();
            if elapsed >= impulse.seconds {
                *slot = None;
            } else {
                let eased =
                    key_easing::ease(impulse.curve, (elapsed / impulse.seconds).max(0.0) as f64)
                        as f32;
                let weight = 1.0 - eased;
                any = true;
                for k in 0..3 {
                    out[k] += impulse.turn[k] * weight;
                    out[3 + k] += impulse.move_[k] * weight;
                }
            }
        }
    });
    if !any {
        return false;
    }
    for i in 0..3 {
        out[i] = out[i].clamp(-MAX_DEGREES, MAX_DEGREES);
        out[3 + i] = out[3 + i].clamp(-MAX_BLOCKS, MAX_BLOCKS);
    }
    true
}

/// Java's `CameraKicks.clear`.
pub fn clear() {
    POOL_STATE.with(|pool| pool.borrow_mut().impulses = [None; POOL]);
}

/// Java's `CameraKicks.strength`: the product of the registered
/// `cameraStrength` suppliers, each clamped to [0, 1] (NaN
/// ignored); 1.0 when none are registered.
pub fn strength() -> f32 {
    if kinds::CAMERA_STRENGTH.is_empty() {
        return 1.0;
    }
    let support = crate::current_config().built_in_mod_support_effective();
    let mut f = 1.0f32;
    for reg in kinds::CAMERA_STRENGTH.list().iter() {
        if !reg.counts(support) {
            continue;
        }
        let result = catch_unwind(AssertUnwindSafe(|| (reg.value)()));
        match result {
            Ok(value) => {
                if !value.is_nan() {
                    f *= value.clamp(0.0, 1.0) as f32;
                }
            }
            Err(_) => kinds::CAMERA_STRENGTH.drop_reg(reg),
        }
    }
    f
}
