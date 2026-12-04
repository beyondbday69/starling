//! Translation lookup for Mod Menu keys, reading `horizon_client::lang` first and
//! falling back to the embedded `native-mods/modmenu/lang/en_us.json` dictionary.

use std::collections::HashMap;
use std::sync::OnceLock;

const EN_US_JSON: &str = include_str!("../../../../../native-mods/modmenu/lang/en_us.json");

fn en_us() -> &'static HashMap<String, String> {
    static MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
    MAP.get_or_init(|| serde_json::from_str(EN_US_JSON).unwrap_or_default())
}

pub fn has_key(key: &str) -> bool {
    horizon_client::lang::get(key).is_some() || en_us().contains_key(key)
}

pub fn tr(key: &str) -> String {
    if let Some(val) = horizon_client::lang::get(key) {
        return val;
    }
    en_us().get(key).cloned().unwrap_or_else(|| key.to_owned())
}

pub fn tr_or(key: &str, fallback: &str) -> String {
    if let Some(val) = horizon_client::lang::get(key) {
        return val;
    }
    en_us()
        .get(key)
        .cloned()
        .unwrap_or_else(|| fallback.to_owned())
}

pub fn tr_args(key: &str, args: &[&str]) -> String {
    let mut s = tr(key);
    for arg in args {
        if let Some(pos) = s.find("%s") {
            s.replace_range(pos..pos + 2, arg);
        }
    }
    s
}
