//! Port of `punchy.client.menu.api.MenuLog`: the menu's log sink
//! (providers report build problems here instead of throwing).

//! A tiny log collector.
#[derive(Clone, Debug, Default)]
pub struct MenuLog {
    pub lines: Vec<String>,
}

impl MenuLog {
    pub fn warn(&mut self, line: impl Into<String>) {
        self.lines.push(line.into());
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}
