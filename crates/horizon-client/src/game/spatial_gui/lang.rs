//! Localization lookup for Spatial GUI, backed by `native-mods/spatial_gui/lang/en_us.json`
//! and Starling's active resource pack language table.

use std::collections::HashMap;
use std::sync::OnceLock;

const EMBEDDED_EN_US: &str = include_str!("../../../../../native-mods/spatial_gui/lang/en_us.json");

static EN_US: OnceLock<HashMap<String, String>> = OnceLock::new();

fn en_us_table() -> &'static HashMap<String, String> {
    EN_US.get_or_init(|| serde_json::from_str(EMBEDDED_EN_US).unwrap_or_default())
}

/// Translates `key`, checking Starling's active language table first and falling back to
/// Spatial GUI's embedded `en_us.json`, or `key` itself if missing.
pub(crate) fn tr(key: &str) -> String {
    let found = crate::lang::get(key);
    if found != key {
        return found;
    }
    en_us_table()
        .get(key)
        .cloned()
        .unwrap_or_else(|| key.to_owned())
}

/// Translates `key` with `{}` / `%s` / `%1$s` positional substitutions.
pub(crate) fn tr_args(key: &str, args: &[&str]) -> String {
    let mut out = tr(key);
    for (idx, arg) in args.iter().enumerate() {
        let indexed = format!("%{}$s", idx + 1);
        if out.contains(&indexed) {
            out = out.replace(&indexed, arg);
        } else if let Some(pos) = out.find("%s") {
            out.replace_range(pos..pos + 2, arg);
        } else if let Some(pos) = out.find("{}") {
            out.replace_range(pos..pos + 2, arg);
        }
    }
    out
}

/// Strips Minecraft `§x` formatting codes for plain-text layout measurements.
pub(crate) fn strip_formatting(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '§' {
            let _ = chars.next();
            continue;
        }
        out.push(ch);
    }
    out
}
