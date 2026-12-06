//! Port of `punchy.client.api.McStackFacts`: the `StackFacts`
//! implementation backed by real item stacks.
//!
//! Java reads data components off an `ItemStack`. The port's
//! adapter reads the `ItemSnapshot`'s component facts — the
//! fields the host glue flattened from those same components.
//! Component ids the snapshot models map as follows:
//! `charged_projectiles` → `charged_crossbow`, the loyalty /
//! riptide enchantments → `has_loyalty` / `has_riptide`, the
//! kinetic-weapon component → `kinetic_weapon`, and the cooldown
//! component state → `on_cooldown`. Any other component id, any
//! NBT key (Java's `usesNbt` is false and `hasNbtKey` always
//! false in this build), a custom name, and custom model data
//! are not carried by the snapshot and answer Java's neutral
//! defaults (`false` / `None` / NaN). Damage values are not
//! carried either: `damaged` is false and `durability` is 1.0,
//! Java's answers for an undamaged / undamageable stack.

use crate::client::state::snapshot::ItemSnapshot;

use super::stack_facts::StackFacts;

/// Java's `McStackFacts`, as an adapter over `ItemSnapshot`.
#[derive(Clone, Copy, Debug, Default)]
pub struct McStackFacts;

impl McStackFacts {
    pub fn new() -> Self {
        Self
    }
}

/// Normalize a component id the way Java's registry keys read:
/// trimmed, lower-case, `minecraft:` prefixed when bare.
fn normalize(id: &str) -> String {
    let s = id.trim().to_ascii_lowercase();
    if s.contains(':') {
        s
    } else {
        format!("minecraft:{s}")
    }
}

impl StackFacts for McStackFacts {
    fn uses_components(&self) -> bool {
        true
    }

    fn uses_nbt(&self) -> bool {
        false
    }

    fn has_component(&self, stack: &ItemSnapshot, id: &str) -> bool {
        if stack.is_empty() {
            return false;
        }
        match normalize(id).as_str() {
            "minecraft:charged_projectiles" => stack.charged_crossbow,
            "minecraft:kinetic_weapon" => stack.kinetic_weapon,
            "minecraft:cooldown" => stack.on_cooldown,
            // The use-animation components the snapshot flattened:
            // a stack whose use animation names one of these has
            // the matching consumable/tool component in vanilla.
            "minecraft:food" => stack.is_food(),
            _ => false,
        }
    }

    fn has_nbt_key(&self, _stack: &ItemSnapshot, _key: &str) -> bool {
        false
    }

    fn custom_name(&self, _stack: &ItemSnapshot) -> Option<String> {
        None
    }

    fn custom_model_data(&self, _stack: &ItemSnapshot) -> f64 {
        f64::NAN
    }

    fn has_enchantment(&self, stack: &ItemSnapshot, id: &str) -> bool {
        if stack.is_empty() {
            return false;
        }
        match normalize(id).as_str() {
            "minecraft:loyalty" => stack.has_loyalty,
            "minecraft:riptide" => stack.has_riptide,
            _ => false,
        }
    }

    fn damaged(&self, _stack: &ItemSnapshot) -> bool {
        false
    }

    fn durability(&self, _stack: &ItemSnapshot) -> f64 {
        1.0
    }
}
