//! Port of `punchy.client.menu.core.Cleanup`: menu close cleanup —
//! the list of things a closing menu must release/reset.

//! What closing the menu resets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cleanup {
    pub clear_search: bool,
    pub close_popups: bool,
    pub release_drag: bool,
}

impl Cleanup {
    /// Java's full close cleanup.
    pub fn full() -> Self {
        Self {
            clear_search: true,
            close_popups: true,
            release_drag: true,
        }
    }
}
