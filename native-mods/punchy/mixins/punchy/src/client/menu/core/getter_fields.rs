//! Port of `punchy.client.menu.core.GetterFields`: reading config
//! fields by name (the generic access the menu's data-driven rows
//! use), over the config's JSON shape.

use crate::config::punchy_config::PunchyConfig;

/// A field's value as JSON, by its persisted name.
pub fn get(config: &PunchyConfig, field: &str) -> Option<serde_json::Value> {
    let text = config.to_json();
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    value.get(field).cloned()
}

/// Set a field by its persisted name (through the JSON shape, then
/// re-parsed so clamping/normalising applies).
pub fn set(config: &mut PunchyConfig, field: &str, value: serde_json::Value) {
    let text = config.to_json();
    let Ok(mut root) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    if let Some(obj) = root.as_object_mut() {
        obj.insert(field.to_string(), value);
    }
    *config = PunchyConfig::from_json(&root.to_string());
}
