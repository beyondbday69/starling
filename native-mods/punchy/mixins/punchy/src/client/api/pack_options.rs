//! Port of `punchy.client.api.PackOptions`: the `modOptions` store
//! `ApiV3.packOption` / `packFlag` / `packNumber` read.
//!
//! Seam: Java's `install` is fed the texts of every pack's compat
//! files by the compat scan; the port takes the same texts as
//! `&[String]` (one JSON document each) from the glue, parses each
//! one's top-level `modOptions` object and merges its entries over
//! the previous files' (later files win, as in Java's `HashMap`
//! puts in scan order). Unreadable files are skipped at debug
//! level, as in Java. The store lives in a thread-local, like the
//! crate's other game-thread state.

use std::cell::RefCell;
use std::collections::HashMap;

use serde_json::Value;

thread_local! {
    static VALUES: RefCell<HashMap<String, Value>> = RefCell::new(HashMap::new());
}

/// Java's `PackOptions.install`: rebuild the store from the compat
/// files' texts.
pub fn install(compat_texts: &[String]) {
    let mut map: HashMap<String, Value> = HashMap::new();
    for text in compat_texts {
        match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(root)) => {
                if let Some(Value::Object(options)) = root.get("modOptions") {
                    for (key, value) in options {
                        map.insert(key.clone(), value.clone());
                    }
                }
            }
            Ok(_) => {}
            Err(error) => {
                log::debug!("Punchy: a compat file could not be read for modOptions: {error}");
            }
        }
    }
    VALUES.with(|values| *values.borrow_mut() = map);
}

fn get(key: Option<&str>) -> Option<Value> {
    let key = key?;
    VALUES.with(|values| values.borrow().get(key).cloned())
}

/// Java's `PackOptions.option` (`ApiV3.packOption`): the stored
/// value's JSON text, or `None` when the key is absent. (Java
/// returns `JsonElement.toString()`; serde_json's `to_string` is
/// the same compact encoding.)
pub fn option(key: Option<&str>) -> Option<String> {
    get(key).map(|value| value.to_string())
}

/// Java's `PackOptions.flag` (`ApiV3.packFlag`): the stored value
/// when it is a boolean, else `fallback`.
pub fn flag(key: Option<&str>, fallback: bool) -> bool {
    match get(key) {
        Some(Value::Bool(value)) => value,
        _ => fallback,
    }
}

/// Java's `PackOptions.number` (`ApiV3.packNumber`): the stored
/// value when it is a number, else `fallback`.
pub fn number(key: Option<&str>, fallback: f64) -> f64 {
    match get(key) {
        Some(Value::Number(value)) => value.as_f64().unwrap_or(fallback),
        _ => fallback,
    }
}

/// Java's `PackOptions.all`: a snapshot of the whole store.
pub fn all() -> HashMap<String, Value> {
    VALUES.with(|values| values.borrow().clone())
}

/// Drop the store (resource reload / test seam; Java replaces it
/// wholesale on the next `install`).
pub fn clear() {
    VALUES.with(|values| values.borrow_mut().clear());
}
