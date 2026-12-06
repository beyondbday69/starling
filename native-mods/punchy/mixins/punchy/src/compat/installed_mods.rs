//! Port of `punchy.compat.InstalledMods`: the cached
//! is-this-mod-installed check every compat class gates on.
//!
//! Java asks the platform loader (`Services.PLATFORM.isModLoaded`)
//! once per id and caches the answer; with no platform it answers
//! false. Here there is no loader to ask from inside the crate:
//! the integrator (which knows the client's native-mod list)
//! feeds the present ids with [`set_present`], and ids never fed
//! read as absent — Java's behaviour when the mod is not loaded.

use std::cell::RefCell;
use std::collections::HashSet;

thread_local! {
    static PRESENT: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// Replace the set of present mod ids (the integrator calls
/// this once the client's mod list is known, and again if it
/// changes).
pub fn set_present(ids: impl IntoIterator<Item = impl Into<String>>) {
    PRESENT.with(|present| {
        let mut present = present.borrow_mut();
        present.clear();
        present.extend(ids.into_iter().map(Into::into));
    });
}

/// Java's `InstalledMods.has`: true when `id` is in the present
/// set the integrator fed.
pub fn is_installed(id: &str) -> bool {
    PRESENT.with(|present| present.borrow().contains(id))
}
