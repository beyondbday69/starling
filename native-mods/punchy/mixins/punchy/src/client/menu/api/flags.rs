//! Port of `punchy.client.menu.api.Flags`: row/tab behaviour flags.

//! Behaviour flags a row or tab can carry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    /// The row is pinned above its tab's sections.
    pub pinned: bool,
    /// The row needs a restart/reload to take effect.
    pub needs_reload: bool,
    /// The row is advanced-only (hidden unless advanced mode is on).
    pub advanced: bool,
}

impl Flags {
    pub fn pinned() -> Self {
        Self {
            pinned: true,
            ..Self::default()
        }
    }
}
