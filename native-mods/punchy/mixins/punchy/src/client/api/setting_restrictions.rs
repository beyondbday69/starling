//! Port of `punchy.client.api.SettingRestrictions`: API mods can
//! force individual Punchy settings off while a condition holds
//! (a compatibility lever: "while my mod is active, no camera
//! animations").
//!
//! The twelve restrictable rows and their indices are Java's
//! `ROWS` / constants verbatim. Restrictions register into the
//! `RESTRICT_SETTING` kind registry as [`Entry`] values;
//! [`off`] answers are cached for 50 ms per row, as in Java.
//! Divergence: Java iterates the registry through `Kinds` /
//! `Budget` directly; the port reads the same registry through
//! the core group's `kinds::RESTRICT_SETTING` and counts a
//! registration in only when `reg.counts(built_in_mod_support)`
//! passes, with the budget/drop seam reduced to a panic-free call
//! (the core group's `Reg` carries the budget state).

use std::cell::Cell;
use std::rc::Rc;

use super::{kinds, reg::Reg};

/// Java's `ROWS`: the settings rows that can be restricted, in
/// index order.
pub const ROWS: [&str; 12] = [
    "general.camera_animations",
    "effects.particles",
    "effects.parts_glow",
    "effects.armor_sleeves",
    "effects.fire_arms",
    "effects.freeze_shake",
    "effects.freeze_snow",
    "effects.mud",
    "effects.burn",
    "world.arm_physics",
    "world.item_physics",
    "world.rp_model_parts",
];

pub const CAMERA: i32 = 0;
pub const PARTICLES: i32 = 1;
pub const GLOW: i32 = 2;
pub const ARMOR: i32 = 3;
pub const FIRE: i32 = 4;
pub const FREEZE_SHAKE: i32 = 5;
pub const FREEZE_SNOW: i32 = 6;
pub const MUD: i32 = 7;
pub const BURN: i32 = 8;
pub const ARM_PHYSICS: i32 = 9;
pub const ITEM_PHYSICS: i32 = 10;
pub const MODEL_PARTS: i32 = 11;

/// Java's `KEEP_NANOS`: a row's answer is cached for 50 ms.
pub const KEEP_NANOS: i64 = 50_000_000;

/// Java's `SettingRestrictions.Entry`: the `RESTRICT_SETTING`
/// registry's value type — the row index and the condition that
/// forces it off.
#[derive(Clone)]
pub struct Entry {
    pub row: i32,
    pub when: Rc<dyn Fn() -> bool>,
}

thread_local! {
    static VALUE: Cell<[bool; 12]> = const { Cell::new([false; 12]) };
    static AT: Cell<[i64; 12]> = const { Cell::new([0; 12]) };
}

/// Java's `add`: register a restriction for `row_id` under the
/// caller's id. A row that cannot be restricted is refused with
/// a warning listing the rows that can.
pub fn add(id: &str, row_id: &str, when: Rc<dyn Fn() -> bool>) {
    let Some(row) = ROWS.iter().position(|held| *held == row_id) else {
        log::warn!(
            "Punchy: {id} asked to restrict the setting {row_id}, which cannot \
             be restricted; the rows that can are {ROWS:?}"
        );
        return;
    };
    kinds::RESTRICT_SETTING.put_named(
        id,
        None,
        Entry {
            row: row as i32,
            when,
        },
    );
    clear();
}

/// Java's `off`: is this row currently forced off by any
/// restriction whose condition holds?
pub fn off(row: i32) -> bool {
    if kinds::RESTRICT_SETTING.is_empty() || !(0..12).contains(&row) {
        return false;
    }
    let now = super::values::now_nanos();
    let at = AT.with(|at| at.get()[row as usize]);
    if at != 0 && now - at < KEEP_NANOS {
        return VALUE.with(|value| value.get()[row as usize]);
    }
    let restricted = who(row).is_some();
    VALUE.with(|value| {
        let mut values = value.get();
        values[row as usize] = restricted;
        value.set(values);
    });
    AT.with(|at| {
        let mut times = at.get();
        times[row as usize] = now;
        at.set(times);
    });
    restricted
}

/// Java's `who`: the id of the first restriction (in registry
/// order) whose condition holds for this row, if any.
fn who(row: i32) -> Option<String> {
    let punchys_on = super::api_registry::built_in_mod_support();
    for reg in kinds::RESTRICT_SETTING.list() {
        let reg: &Reg<Entry> = &reg;
        if reg.value.row == row && reg.counts(punchys_on) && (reg.value.when)() {
            return Some(reg.id.clone());
        }
    }
    None
}

/// Java's `rowOf`: a row id's index, or -1.
pub fn row_of(row_id: &str) -> i32 {
    ROWS.iter()
        .position(|held| *held == row_id)
        .map(|i| i as i32)
        .unwrap_or(-1)
}

/// Java's `whoNow`: [`who`] without the cache.
pub fn who_now(row: i32) -> Option<String> {
    if kinds::RESTRICT_SETTING.is_empty() {
        None
    } else {
        who(row)
    }
}

/// Java's `clear`: drop the cached answers.
pub fn clear() {
    AT.with(|at| at.set([0; 12]));
}
