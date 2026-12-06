//! Port of `punchy.client.tuning.MixPackKeybinds`: the key definitions of the
//! mix-pack page. The host has no per-mod keybind registration (see
//! STAGE3_NOTES.md), so definitions are data: names (lang keys under
//! `key.punchy.…`) and Java's default key names, matched by the glue
//! at the key hook exactly as the inspect key already is.

//! One key definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyDef {
    /// The translation key (`key.punchy.…` in the lang files).
    pub lang_key: &'static str,
    /// Java's default binding (a key name, or `key.keyboard.…` id).
    pub default_key: &'static str,
}

/// The category's lang key.
pub const CATEGORY_KEY: &str = "key.category.punchy.mixpacks";

/// The definitions, in Java's declaration order.
pub fn definitions() -> &'static [KeyDef] {
    &[
        KeyDef {
            lang_key: "key.punchy.open_config",
            default_key: "key.keyboard.p",
        },
        KeyDef {
            lang_key: "key.punchy.open_main_menu",
            default_key: "key.keyboard.m",
        },
    ]
}

/// Look a definition up by its lang key.
pub fn find(lang_key: &str) -> Option<KeyDef> {
    definitions()
        .iter()
        .copied()
        .find(|d| d.lang_key == lang_key)
}
