//! Port of `punchy.Punchy`: the mod id and the shared compat-edit
//! target slot. Java's mutable static becomes a thread-local (the
//! crate is single-threaded game code, like the engine store).

use std::cell::RefCell;

pub const MOD_ID: &str = "punchy";

thread_local! {
    /// Java's `Punchy.ACTIVE_COMPAT_EDIT_TARGET`.
    static ACTIVE_COMPAT_EDIT_TARGET: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub fn active_compat_edit_target() -> Option<String> {
    ACTIVE_COMPAT_EDIT_TARGET.with(|slot| slot.borrow().clone())
}

pub fn set_active_compat_edit_target(target: Option<String>) {
    ACTIVE_COMPAT_EDIT_TARGET.with(|slot| *slot.borrow_mut() = target);
}
