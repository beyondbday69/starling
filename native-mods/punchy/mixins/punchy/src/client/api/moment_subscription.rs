//! Port of `punchy.client.api.MomentSubscription`: one
//! `onMoment` registration — a name prefix and the listener to
//! call for moments under it.
//!
//! Prefix semantics (Java's `hears`): an empty prefix hears
//! every moment; a prefix ending in `:` hears every name that
//! starts with it (a namespace/branch subscription); any other
//! prefix hears only the exact name. Prefixes are stored
//! normalized by `Moments::listen` (`Moments::name_of`), as in
//! Java.

use crate::api::punchy_api::MomentListener;

/// Java's `MomentSubscription` (the `MOMENT_LISTENERS` registry's
/// value type).
#[derive(Clone)]
pub struct MomentSubscription {
    /// The normalized prefix (empty = all moments).
    pub prefix: String,
    /// The listener to dispatch matching moments to.
    pub listener: MomentListener,
}

impl MomentSubscription {
    /// Java's constructor (which rejects a null listener; the
    /// `Rc` alias cannot be null here).
    pub fn new(prefix: String, listener: MomentListener) -> Self {
        Self { prefix, listener }
    }

    /// Java's `hears(name)`.
    pub fn hears(&self, name: &str) -> bool {
        if self.prefix.is_empty() {
            true
        } else if self.prefix.ends_with(':') {
            name.starts_with(&self.prefix)
        } else {
            name == self.prefix
        }
    }
}
