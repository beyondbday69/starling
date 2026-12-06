//! Port of `punchy.client.menu.core.ui.ShellExtension`: a shell
//! extension point — extra content a provider adds to the shell
//! (Stage 7 API mods use this; Punchy's own shell has none).

//! A shell extension: an id and the tab it attaches to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellExtension {
    pub id: String,
    pub tab_id: String,
}
