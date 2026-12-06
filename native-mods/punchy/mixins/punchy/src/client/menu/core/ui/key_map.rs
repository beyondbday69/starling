//! Port of `punchy.client.menu.core.ui.KeyMap`: the keybinding
//! rows' model — definitions with their current bindings, and
//! conflict detection.

use crate::client::menu::api::key_entry::KeyEntry;

/// The key map.
#[derive(Clone, Debug, Default)]
pub struct KeyMap {
    pub entries: Vec<KeyEntry>,
}

impl KeyMap {
    /// Entries sharing a binding with another entry (conflicts).
    pub fn conflicts(&self) -> Vec<&KeyEntry> {
        self.entries
            .iter()
            .filter(|e| {
                !e.is_unbound()
                    && self
                        .entries
                        .iter()
                        .filter(|o| o.binding == e.binding)
                        .count()
                        > 1
            })
            .collect()
    }

    pub fn rebind(&mut self, lang_key: &str, binding: &str) {
        if let Some(entry) = self.entries.iter_mut().find(|e| e.lang_key == lang_key) {
            entry.binding = binding.to_string();
        }
    }
}
