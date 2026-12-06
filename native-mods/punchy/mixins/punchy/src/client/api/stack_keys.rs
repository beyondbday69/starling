//! Port of `punchy.client.api.StackKeys`: the stack-detail half of
//! a selector — required components / NBT keys, a custom-name
//! glob, a custom-model-data range, required enchantments, a
//! damaged flag and a durability ceiling, all read through
//! `StackFacts`.
//!
//! Grammar (Java's `of`, all keys optional; a selector with none
//! of them has no `StackKeys` at all): `components` and
//! `enchantments` are string lists defaulting to the `minecraft:`
//! namespace at test time, `nbt` a string list used verbatim,
//! `name` a glob matched case-insensitively against the custom
//! name, `custom_model_data` a number, a `[min, max]` pair or a
//! `{min, max}` object, `damaged` a boolean (or its string form),
//! `durability_below` a number.

use serde_json::{Map, Value};

use crate::client::state::snapshot::ItemSnapshot;

use super::selector::{glob_match, strings};
use super::stack_facts::StackFacts;

/// Java's `StackKeys`.
#[derive(Clone, Debug, Default)]
pub struct StackKeys {
    components: Vec<String>,
    nbt: Vec<String>,
    name_glob: Option<String>,
    has_model_data: bool,
    model_min: f64,
    model_max: f64,
    enchantments: Vec<String>,
    damaged: Option<bool>,
    durability_below: f64,
}

impl StackKeys {
    /// Java's `StackKeys.of`: parse the keys out of a match
    /// object; `None` when the object carries none of them.
    pub fn of(object: &Map<String, Value>) -> Option<Self> {
        let mut keys = Self {
            durability_below: f64::NAN,
            ..Self::default()
        };
        let mut any = false;
        for component in strings(object.get("components")) {
            keys.components.push(component.trim().to_lowercase());
            any = true;
        }
        for key in strings(object.get("nbt")) {
            keys.nbt.push(key.trim().to_string());
            any = true;
        }
        if let Some(Value::String(name)) = object.get("name") {
            if !name.trim().is_empty() {
                keys.name_glob = Some(name.trim().to_string());
                any = true;
            }
        }
        if let Some(range) = object.get("custom_model_data") {
            if keys.read_range(range) {
                any = true;
            }
        }
        for enchantment in strings(object.get("enchantments")) {
            keys.enchantments.push(enchantment.trim().to_lowercase());
            any = true;
        }
        if let Some(value) = object.get("damaged") {
            if let Some(flag) = value
                .as_bool()
                .or_else(|| value.as_str().map(|text| text.eq_ignore_ascii_case("true")))
            {
                keys.damaged = Some(flag);
                any = true;
            } else if value.is_string() || value.is_boolean() {
                // Java: a non-boolean primitive still counts as a
                // key, parsed with Boolean.valueOf (only "true").
                keys.damaged = Some(false);
                any = true;
            }
        }
        if let Some(value) = object.get("durability_below") {
            if value.is_number() || value.is_string() {
                keys.durability_below = value
                    .as_f64()
                    .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
                    .unwrap_or(f64::NAN);
                if !keys.durability_below.is_nan() || value.is_number() {
                    any = true;
                }
            }
        }
        if any { Some(keys) } else { None }
    }

    /// Java's `readRange`: a number is a point range, a 2-array a
    /// `[min, max]` range, an object takes `min` / `max` with
    /// infinite defaults; anything unreadable clears the range.
    fn read_range(&mut self, element: &Value) -> bool {
        let parsed = (|| -> Option<(f64, f64)> {
            match element {
                Value::Number(number) => {
                    let value = number.as_f64()?;
                    Some((value, value))
                }
                Value::Array(items) if items.len() == 2 => {
                    Some((items[0].as_f64()?, items[1].as_f64()?))
                }
                Value::Object(object) => Some((
                    object
                        .get("min")
                        .and_then(Value::as_f64)
                        .unwrap_or(f64::NEG_INFINITY),
                    object
                        .get("max")
                        .and_then(Value::as_f64)
                        .unwrap_or(f64::INFINITY),
                )),
                _ => None,
            }
        })();
        match parsed {
            Some((min, max)) => {
                self.model_min = min;
                self.model_max = max;
                self.has_model_data = true;
            }
            None => self.has_model_data = false,
        }
        self.has_model_data
    }

    /// Java's `StackKeys.test`: every named key must hold.
    /// Components are only consulted when the facts use
    /// components, NBT keys only when they use NBT (Java skips
    /// each family on versions that do not have it).
    pub fn test(&self, stack: &ItemSnapshot, facts: &dyn StackFacts) -> bool {
        if facts.uses_components() {
            for component in &self.components {
                if !facts.has_component(stack, &with_minecraft_namespace(component)) {
                    return false;
                }
            }
        }
        if facts.uses_nbt() {
            for key in &self.nbt {
                if !facts.has_nbt_key(stack, key) {
                    return false;
                }
            }
        }
        if let Some(glob) = &self.name_glob {
            match facts.custom_name(stack) {
                Some(name) if glob_match(glob, &name, true) => {}
                _ => return false,
            }
        }
        if self.has_model_data {
            let value = facts.custom_model_data(stack);
            if value.is_nan() || value < self.model_min || value > self.model_max {
                return false;
            }
        }
        for enchantment in &self.enchantments {
            if !facts.has_enchantment(stack, &with_minecraft_namespace(enchantment)) {
                return false;
            }
        }
        if let Some(damaged) = self.damaged {
            if facts.damaged(stack) != damaged {
                return false;
            }
        }
        self.durability_below.is_nan() || facts.durability(stack) < self.durability_below
    }
}

/// Java's inline defaulting: an id with no `:` lives in
/// `minecraft:`.
fn with_minecraft_namespace(id: &str) -> String {
    if id.contains(':') {
        id.to_string()
    } else {
        format!("minecraft:{id}")
    }
}
