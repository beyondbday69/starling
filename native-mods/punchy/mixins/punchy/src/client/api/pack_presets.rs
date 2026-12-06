//! Port of `punchy.client.api.PackPresets`: the settings presets
//! packs ship — a titled bundle of plain setting values, a mix
//! selection and a tuning document, offered in the menu under a
//! name built from the pack's file name and the preset's title.
//!
//! Seam: Java's `install` is fed `(pack id, file text)` pairs by
//! the preset scan; the port takes the same pairs as abstract
//! inputs. Preset names keep Java's shape: `From <pack>: <title>`
//! (the pack id minus a `file/` prefix and a `.zip` suffix) — a
//! display name built from data, not a hardcoded UI string; the
//! menu renders it as-is, as Java does.

use std::cell::RefCell;
use std::collections::HashMap;

use serde_json::Value;

thread_local! {
    static PRESETS: RefCell<Vec<Preset>> = const { RefCell::new(Vec::new()) };
}

/// Java's `PackPresets.Preset`.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub name: String,
    /// Plain (primitive) setting values by row id.
    pub settings: HashMap<String, Value>,
    /// The preset's tuning document as JSON text, if any.
    pub tuning: Option<String>,
    /// The preset's mix selection: subject -> option id.
    pub mix: HashMap<String, String>,
}

/// Java's `PackPresets.install`: rebuild the preset map from
/// `(pack id, file text)` pairs, in scan order.
pub fn install(files: &[(String, String)]) {
    // Java's LinkedHashMap: insertion order, a repeated name
    // replaces in place.
    let mut map: Vec<Preset> = Vec::new();
    for (pack, text) in files {
        match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(object)) => {
                if let Some(preset) = read(pack, &object) {
                    match map.iter_mut().find(|held| held.name == preset.name) {
                        Some(held) => *held = preset,
                        None => map.push(preset),
                    }
                }
            }
            Ok(_) => {}
            Err(error) => {
                log::warn!("Punchy: a preset of {pack} could not be read: {error}");
            }
        }
    }
    PRESETS.with(|presets| *presets.borrow_mut() = map);
}

/// Java's `read`: one preset file. A file without a title is
/// skipped with a warning, as in Java.
fn read(pack: &str, object: &serde_json::Map<String, Value>) -> Option<Preset> {
    let Some(title) = object.get("title").and_then(|value| match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }) else {
        log::warn!("Punchy: a preset of {pack} has no title, so it was skipped");
        return None;
    };
    let mut settings: HashMap<String, Value> = HashMap::new();
    if let Some(Value::Object(entries)) = object.get("settings") {
        for (key, value) in entries {
            if value.is_string() || value.is_number() || value.is_boolean() {
                settings.insert(key.clone(), value.clone());
            }
        }
    }
    let mut mix: HashMap<String, String> = HashMap::new();
    if let Some(Value::Object(entries)) = object.get("mix") {
        for (key, value) in entries {
            if let Some(text) = value.as_str() {
                mix.insert(key.clone(), text.to_string());
            } else if let Some(number) = value.as_f64() {
                mix.insert(key.clone(), number.to_string());
            } else if let Some(flag) = value.as_bool() {
                mix.insert(key.clone(), flag.to_string());
            }
        }
    }
    let tuning = match object.get("tuning") {
        Some(value @ Value::Object(_)) => Some(value.to_string()),
        _ => None,
    };
    let pack_name = pack.strip_prefix("file/").unwrap_or(pack);
    let pack_name = pack_name.strip_suffix(".zip").unwrap_or(pack_name);
    Some(Preset {
        name: format!("From {pack_name}: {}", title.trim()),
        settings,
        tuning,
        mix,
    })
}

/// Java's `PackPresets.names`: the preset names, in install order.
pub fn names() -> Vec<String> {
    PRESETS.with(|presets| {
        presets
            .borrow()
            .iter()
            .map(|preset| preset.name.clone())
            .collect()
    })
}

/// Java's `PackPresets.find`.
pub fn find(name: Option<&str>) -> Option<Preset> {
    let name = name?;
    PRESETS.with(|presets| {
        presets
            .borrow()
            .iter()
            .find(|preset| preset.name == name)
            .cloned()
    })
}

/// Drop the presets (reload seam; Java replaces them wholesale on
/// the next `install`).
pub fn clear() {
    PRESETS.with(|presets| presets.borrow_mut().clear());
}
