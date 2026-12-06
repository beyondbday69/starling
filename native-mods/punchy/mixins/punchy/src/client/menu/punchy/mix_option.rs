//! Port of `punchy.client.menu.punchy.MixOption`: one selectable
//! mix option (a pack) for the Mix page.

//! A mix option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MixOption {
    pub id: String,
    pub is_compat: bool,
}

impl MixOption {
    /// Java's `isMixCompatOption`: compat packs carry the marker in
    /// their id set (the page supplies the set; ids from the built-in
    /// pack are never compat).
    pub fn is_default(&self) -> bool {
        self.id == crate::config::punchy_tuning_config::MIX_DEFAULT_OPTION_ID
    }
}
