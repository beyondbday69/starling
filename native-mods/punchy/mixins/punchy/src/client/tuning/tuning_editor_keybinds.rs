//! Port of `punchy.client.tuning.TuningEditorKeybinds`: the key definitions of the
//! tuning workbench editor. The host has no per-mod keybind registration (see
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
pub const CATEGORY_KEY: &str = "key.category.punchy.tuning_editor";

/// The definitions, in Java's declaration order.
pub fn definitions() -> &'static [KeyDef] {
    &[
        KeyDef {
            lang_key: "key.punchy.tuning.toggle_pivot",
            default_key: "key.keyboard.v",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.toggle_context",
            default_key: "key.keyboard.c",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.cycle_kind",
            default_key: "key.keyboard.tab",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.toggle_specificity",
            default_key: "key.keyboard.g",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.toggle_hand",
            default_key: "key.keyboard.h",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.cycle_mode",
            default_key: "key.keyboard.m",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.cycle_axis",
            default_key: "key.keyboard.x",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.save",
            default_key: "key.keyboard.s",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.open_editor",
            default_key: "key.keyboard.o",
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
