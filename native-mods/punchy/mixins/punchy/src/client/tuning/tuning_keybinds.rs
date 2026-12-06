//! Port of `punchy.client.tuning.TuningKeybinds`: the key definitions of the
//! tuning editor. The host has no per-mod keybind registration (see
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
pub const CATEGORY_KEY: &str = "key.category.punchy.tuning";

/// The definitions, in Java's declaration order.
pub fn definitions() -> &'static [KeyDef] {
    &[
        KeyDef {
            lang_key: "key.punchy.tuning.axis_x",
            default_key: "key.keyboard.x",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.axis_y",
            default_key: "key.keyboard.y",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.axis_z",
            default_key: "key.keyboard.z",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.toggle_mode",
            default_key: "key.keyboard.m",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.target_arm_right",
            default_key: "key.keyboard.right",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.target_arm_left",
            default_key: "key.keyboard.left",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.target_item_right",
            default_key: "key.keyboard.down",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.target_item_left",
            default_key: "key.keyboard.up",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.increase",
            default_key: "key.keyboard.equal",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.decrease",
            default_key: "key.keyboard.minus",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.reset",
            default_key: "key.keyboard.r",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.print",
            default_key: "key.keyboard.p",
        },
        KeyDef {
            lang_key: "key.punchy.tuning.save_session",
            default_key: "key.keyboard.s",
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
