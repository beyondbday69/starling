//! Port of `punchy.client.api.Budget`: per-registration call
//! timing. To keep the timing itself cheap, only the first 256
//! calls are all timed; after that, one call in sixteen is. Every
//! two seconds of wall time the window's average is published to
//! the registration (diagnostics reads it), and an average over
//! four times the registration's budget marks it slow and logs
//! once per crossing.
//!
//! Divergence: Java disables the budget with the system property
//! `punchy.api.budget=off`; the port reads the environment variable
//! `PUNCHY_API_BUDGET=off` once, there being no system properties
//! here. Java's `System.nanoTime` becomes a monotonic clock based
//! on `std::time::Instant`.

use std::sync::OnceLock;
use std::time::Instant;

use super::ids;
use super::reg::Reg;

/// Java's `Budget.WINDOW_NANOS` (two seconds).
const WINDOW_NANOS: i64 = 2_000_000_000;

fn base() -> &'static Instant {
    static BASE: OnceLock<Instant> = OnceLock::new();
    BASE.get_or_init(Instant::now)
}

/// Monotonic nanoseconds (Java's `System.nanoTime`).
pub fn nanos() -> i64 {
    base().elapsed().as_nanos() as i64
}

fn off() -> bool {
    static OFF: OnceLock<bool> = OnceLock::new();
    *OFF.get_or_init(|| std::env::var("PUNCHY_API_BUDGET").is_ok_and(|value| value == "off"))
}

/// Java's `Budget.begin`: the start stamp to hand to
/// [`end`], or 0 when this call is not timed.
pub fn begin<T>(reg: &Reg<T>) -> i64 {
    if off() {
        return 0;
    }
    let mut stats = reg.stats.borrow_mut();
    stats.calls += 1;
    let calls = stats.calls;
    if calls > 256 && calls % 16 != 0 {
        0
    } else {
        nanos()
    }
}

/// Java's `Budget.end`.
pub fn end<T>(reg: &Reg<T>, started: i64) {
    if started == 0 {
        return;
    }
    let now = nanos();
    let mut stats = reg.stats.borrow_mut();
    stats.timed += 1;
    stats.timed_nanos += now - started;
    if stats.window_start == 0 {
        stats.window_start = started;
    } else if now - stats.window_start >= WINDOW_NANOS {
        let average = if stats.timed == 0 {
            0.0
        } else {
            stats.timed_nanos as f32 / 1000.0 / stats.timed as f32
        };
        stats.average_micros = average;
        let budget = ids::budget_micros(&reg.id, reg_default_micros(reg));
        if average > budget as f32 * 4.0 {
            if !stats.slow {
                stats.slow = true;
                log::warn!(
                    "Punchy API: the {} callback of {} is slow: {} microseconds a call on average, over four times its budget of {}",
                    reg.kind_name,
                    reg.id,
                    average.round() as i64,
                    budget
                );
            }
        } else {
            stats.slow = false;
        }
        stats.timed = 0;
        stats.timed_nanos = 0;
        stats.window_start = now;
    }
}

/// The budget default of the registration's kind, by kind name:
/// kinds are statics, so the default is recovered from the global
/// kind list rather than a back-reference (Java reads
/// `reg.kind.defaultMicros`).
fn reg_default_micros<T>(reg: &Reg<T>) -> i32 {
    super::kinds::default_micros_of(reg.kind_name)
}
