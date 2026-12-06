//! Port of `punchy.compat.OptionalClasses`: the cached
//! is-this-class-present check.
//!
//! Java resolves the class name through `Reflect.find`
//! (a `Class.forName` probe) and caches the answer per name.
//! Class loading has no counterpart here; the integrator feeds
//! the names that exist in this client with [`set_present`]
//! (typically the entry-point classes of the native mods it
//! loaded), and a name never fed reads as absent — the answer
//! Java gives when the class cannot be loaded.

use std::cell::RefCell;
use std::collections::HashSet;

thread_local! {
    static PRESENT: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// Replace the set of present class names.
pub fn set_present(names: impl IntoIterator<Item = impl Into<String>>) {
    PRESENT.with(|present| {
        let mut present = present.borrow_mut();
        present.clear();
        present.extend(names.into_iter().map(Into::into));
    });
}

/// Java's `OptionalClasses.present`.
pub fn present(name: &str) -> bool {
    PRESENT.with(|present| present.borrow().contains(name))
}
