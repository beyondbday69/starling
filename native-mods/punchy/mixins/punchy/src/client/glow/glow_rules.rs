//! Port of `punchy.client.glow.GlowRules`: the glow/shading
//! rules loaded from pack files (`punchy/glow/*.json` in a pack,
//! falling back to the mod's shipped defaults) — a rule claims
//! items and/or textures and sets their shading, additive,
//! depth-test and fullbright treatment. Resolution is
//! first-match-wins per property, with global defaults under
//! everything (Java's `shading(itemId, texture)`).

use super::glow_types::Shading;
use serde_json::Value;

/// One glow rule (a pack file's entry).
#[derive(Clone, Debug)]
pub struct GlowRule {
    pub item: Option<String>,
    pub texture: Option<String>,
    pub shading: Option<bool>,
    pub additive: Option<bool>,
    pub depth_test: Option<bool>,
    pub fullbright: Option<bool>,
}

/// The loaded rule set.
#[derive(Clone, Debug, Default)]
pub struct GlowRules {
    rules: Vec<GlowRule>,
}

impl GlowRules {
    /// Parse a rules file (`{"rules": [...]}` or a bare array).
    /// A bad file yields no rules, not an error — a pack's typo
    /// must not break rendering (Java's behaviour).
    pub fn parse(json: &str) -> GlowRules {
        let Ok(value) = serde_json::from_str::<Value>(json) else {
            return GlowRules::default();
        };
        let entries = match &value {
            Value::Array(entries) => entries.clone(),
            Value::Object(map) => map
                .get("rules")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let rules = entries
            .iter()
            .map(|entry| GlowRule {
                item: entry
                    .get("item")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                texture: entry
                    .get("texture")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                shading: entry.get("shading").and_then(Value::as_bool),
                additive: entry.get("additive").and_then(Value::as_bool),
                depth_test: entry.get("depth_test").and_then(Value::as_bool),
                fullbright: entry.get("fullbright").and_then(Value::as_bool),
            })
            .collect();
        GlowRules { rules }
    }

    /// The mod's built-in defaults (Java's `defaultRules`): the
    /// enchantment-glint-like items glow fullbright without
    /// directional shading.
    pub fn defaults() -> GlowRules {
        let mut rules = GlowRules::default();
        for item in ["minecraft:enchanted_book", "minecraft:experience_bottle"] {
            rules.rules.push(GlowRule {
                item: Some(item.to_string()),
                texture: None,
                shading: Some(false),
                additive: None,
                depth_test: None,
                fullbright: Some(true),
            });
        }
        rules
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// The shading verdict for an item/texture pair: the first
    /// rule matching each property wins, over the defaults
    /// (directional shading on, nothing fullbright).
    pub fn shading(&self, item_id: &str, texture: &str) -> Shading {
        let mut out = Shading::default();
        let mut resolved = [false; 4];
        for rule in &self.rules {
            if !matches_rule(rule, item_id, texture) {
                continue;
            }
            if !resolved[0] && rule.shading.is_some() {
                out.shading = rule.shading.unwrap();
                resolved[0] = true;
            }
            if !resolved[1] && rule.fullbright.is_some() {
                out.fullbright = rule.fullbright.unwrap();
                resolved[1] = true;
            }
            if !resolved[2] && rule.additive.is_some() {
                out.additive = rule.additive.unwrap();
                resolved[2] = true;
            }
            if !resolved[3] && rule.depth_test.is_some() {
                out.depth_test = rule.depth_test.unwrap();
                resolved[3] = true;
            }
            if resolved.iter().all(|done| *done) {
                break;
            }
        }
        out
    }
}

/// Whether a rule claims an item/texture pair: a rule matches
/// when every field it sets matches (an id without a namespace
/// matches by path, as Java's id comparison does).
fn matches_rule(rule: &GlowRule, item_id: &str, texture: &str) -> bool {
    if let Some(item) = &rule.item
        && !id_matches(item, item_id)
    {
        return false;
    }
    if let Some(wanted) = &rule.texture
        && !texture.ends_with(wanted.as_str())
        && texture != wanted
    {
        return false;
    }
    true
}

fn id_matches(rule_id: &str, item_id: &str) -> bool {
    rule_id == item_id || (!rule_id.contains(':') && item_id.rsplit(':').next() == Some(rule_id))
}
