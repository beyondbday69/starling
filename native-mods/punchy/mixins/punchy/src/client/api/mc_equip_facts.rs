//! Port of `punchy.client.api.McEquipFacts`: the `EquipFacts`
//! implementation backed by real item stacks' data components.
//!
//! Java compares `TypedDataComponent` values on two `ItemStack`s.
//! The port's adapter compares what the `ItemSnapshot` carries:
//! the item id plus its flattened component facts
//! (`charged_crossbow`, `has_loyalty`, `has_riptide`,
//! `kinetic_weapon`, `on_cooldown`, and the use-animation fields).
//! A named component the snapshot models compares by its fact; a
//! named component it does not model cannot differ observably,
//! so it never makes `differs` true and is ignored by
//! `same_except` — the same outcome Java reaches for a component
//! type missing from the registry.
//!
//! Java's `ignoredByPunchy` (the `minecraft:damage` component and
//! every non-`minecraft:` component type are always ignored by
//! `sameExcept`) is kept: damage is not a snapshot fact, and
//! non-`minecraft:` names are skipped when building the ignore
//! set's effect, exactly as in Java.

use crate::client::state::snapshot::ItemSnapshot;

use super::equip_facts::EquipFacts;

/// Java's `McEquipFacts`, as an adapter over `ItemSnapshot`.
#[derive(Clone, Copy, Debug, Default)]
pub struct McEquipFacts;

impl McEquipFacts {
    pub fn new() -> Self {
        Self
    }
}

/// Java's `normalize`: trim, lower-case, prefix `minecraft:`
/// when the id has no namespace.
fn normalize(id: &str) -> String {
    let s = id.trim().to_ascii_lowercase();
    if s.contains(':') {
        s
    } else {
        format!("minecraft:{s}")
    }
}

/// One snapshot fact addressed by component id, or `None` when
/// the snapshot does not model that component.
fn fact(stack: &ItemSnapshot, normalized_id: &str) -> Option<bool> {
    match normalized_id {
        "minecraft:charged_projectiles" => Some(stack.charged_crossbow),
        "minecraft:kinetic_weapon" => Some(stack.kinetic_weapon),
        "minecraft:cooldown" => Some(stack.on_cooldown),
        _ => None,
    }
}

/// Enchantment facts addressed by component id (the enchantments
/// component's observable subset on the snapshot).
fn enchant_fact(stack: &ItemSnapshot, normalized_id: &str) -> Option<bool> {
    match normalized_id {
        "minecraft:loyalty" => Some(stack.has_loyalty),
        "minecraft:riptide" => Some(stack.has_riptide),
        _ => None,
    }
}

impl EquipFacts for McEquipFacts {
    fn differs(
        &self,
        a: &ItemSnapshot,
        b: &ItemSnapshot,
        components: &[String],
        _nbt: &[String],
    ) -> bool {
        // Java requires a non-empty component list (the nbt list
        // is accepted but unused by this implementation, as in
        // Java, where component-era stacks have no NBT compare).
        if components.is_empty() {
            return false;
        }
        for name in components {
            let id = normalize(name);
            if let Some(f) = fact(a, &id).or_else(|| enchant_fact(a, &id)) {
                let other = fact(b, &id).or_else(|| enchant_fact(b, &id)).unwrap_or(f);
                if f != other {
                    return true;
                }
            }
        }
        false
    }

    fn same_except(
        &self,
        a: &ItemSnapshot,
        b: &ItemSnapshot,
        components: &[String],
        _nbt: &[String],
    ) -> bool {
        let ignored: Vec<String> = components.iter().map(|s| normalize(s)).collect();
        // Java walks every component on either stack. The
        // snapshot's component surface is its id, its use
        // animation/duration, and its facts; compare each unless
        // ignored or Punchy-ignored.
        if a.id != b.id {
            return false;
        }
        let ignored_enchants = |id: &str| ignored.iter().any(|i| i == id);
        if !ignored_enchants("minecraft:enchantments") {
            if a.has_loyalty != b.has_loyalty || a.has_riptide != b.has_riptide {
                return false;
            }
        }
        if !ignored.contains(&"minecraft:charged_projectiles".to_string())
            && a.charged_crossbow != b.charged_crossbow
        {
            return false;
        }
        if !ignored.contains(&"minecraft:kinetic_weapon".to_string())
            && a.kinetic_weapon != b.kinetic_weapon
        {
            return false;
        }
        if !ignored.contains(&"minecraft:use_animation".to_string())
            && (a.use_animation != b.use_animation || a.use_duration_ticks != b.use_duration_ticks)
        {
            return false;
        }
        // `minecraft:damage` is Punchy-ignored (and not a snapshot
        // fact); count and cooldown are per-stack state Java's
        // component walk would see — the snapshot's count is not
        // a component in Java either (it lives outside the
        // component map), so it is not compared; `on_cooldown`
        // likewise is not a component.
        true
    }
}
