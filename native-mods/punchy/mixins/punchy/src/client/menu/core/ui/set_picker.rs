//! Port of `punchy.client.menu.core.ui.SetPicker`: a picker over
//! a set of string values (multi-select).

use std::collections::BTreeSet;

/// A multi-select picker.
#[derive(Clone, Debug, Default)]
pub struct SetPicker {
    pub available: Vec<String>,
    pub chosen: BTreeSet<String>,
}

impl SetPicker {
    pub fn toggle(&mut self, value: &str) {
        if !self.chosen.remove(value) {
            self.chosen.insert(value.to_string());
        }
    }

    pub fn is_chosen(&self, value: &str) -> bool {
        self.chosen.contains(value)
    }
}
