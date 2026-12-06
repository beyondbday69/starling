//! Port of `punchy.client.menu.core.ui.ShellSearch`: the shell's
//! search box state.

//! The search box.
#[derive(Clone, Debug, Default)]
pub struct ShellSearch {
    pub query: String,
    pub focused: bool,
}

impl ShellSearch {
    pub fn active(&self) -> bool {
        !self.query.trim().is_empty()
    }

    pub fn clear(&mut self) {
        self.query.clear();
    }
}
