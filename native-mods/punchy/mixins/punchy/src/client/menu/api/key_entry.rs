//! Port of `punchy.client.menu.api.KeyEntry`: a keybinding row's
//! data — the definition's lang key and its current binding name.

//! A keybinding entry in the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyEntry {
    /// The definition's lang key (`key.punchy.…`).
    pub lang_key: String,
    /// The bound key's name (a `key.keyboard.…` id or a bare name).
    pub binding: String,
}

impl KeyEntry {
    pub fn new(lang_key: &str, binding: &str) -> Self {
        Self {
            lang_key: lang_key.to_string(),
            binding: binding.to_string(),
        }
    }

    pub fn is_unbound(&self) -> bool {
        self.binding.is_empty() || self.binding == "key.keyboard.unknown"
    }
}
