//! The enchantment picker and its preview-item defaults, available before a world loads.

use std::borrow::Cow;

pub struct Entry {
    pub id: &'static str,
    pub item: &'static str,
    pub max_level: i32,
}

macro_rules! catalog {
    ($($id:literal => ($item:literal, $max:literal)),+ $(,)?) => {
        pub const VANILLA: &[Entry] = &[$(Entry {
            id: concat!("minecraft:", $id),
            item: concat!("minecraft:", $item),
            max_level: $max,
        }),+];
    };
}

catalog! {
    "aqua_affinity" => ("diamond_helmet", 1),
    "bane_of_arthropods" => ("diamond_sword", 5),
    "binding_curse" => ("diamond_helmet", 1),
    "blast_protection" => ("diamond_chestplate", 4),
    "breach" => ("mace", 4),
    "channeling" => ("trident", 1),
    "density" => ("mace", 5),
    "depth_strider" => ("diamond_boots", 3),
    "efficiency" => ("diamond_pickaxe", 5),
    "feather_falling" => ("diamond_boots", 4),
    "fire_aspect" => ("diamond_sword", 2),
    "fire_protection" => ("diamond_chestplate", 4),
    "flame" => ("bow", 1),
    "fortune" => ("diamond_pickaxe", 3),
    "frost_walker" => ("diamond_boots", 2),
    "impaling" => ("trident", 5),
    "infinity" => ("bow", 1),
    "knockback" => ("diamond_sword", 2),
    "looting" => ("diamond_sword", 3),
    "loyalty" => ("trident", 3),
    "luck_of_the_sea" => ("fishing_rod", 3),
    "lure" => ("fishing_rod", 3),
    "mending" => ("diamond_pickaxe", 1),
    "multishot" => ("crossbow", 1),
    "piercing" => ("crossbow", 4),
    "power" => ("bow", 5),
    "projectile_protection" => ("diamond_chestplate", 4),
    "protection" => ("diamond_chestplate", 4),
    "punch" => ("bow", 2),
    "quick_charge" => ("crossbow", 3),
    "respiration" => ("diamond_helmet", 3),
    "riptide" => ("trident", 3),
    "sharpness" => ("diamond_sword", 5),
    "silk_touch" => ("diamond_pickaxe", 1),
    "smite" => ("diamond_sword", 5),
    "soul_speed" => ("diamond_boots", 3),
    "sweeping_edge" => ("diamond_sword", 3),
    "swift_sneak" => ("diamond_leggings", 3),
    "thorns" => ("diamond_chestplate", 3),
    "unbreaking" => ("diamond_pickaxe", 3),
    "vanishing_curse" => ("diamond_sword", 1),
    "wind_burst" => ("mace", 3),
}

fn entry(id: &str) -> Option<&'static Entry> {
    let path = match id.split_once(':') {
        Some(("minecraft", path)) => path,
        Some(_) => return None,
        None => id,
    };
    let path = if path == "sweeping" {
        "sweeping_edge"
    } else {
        path
    };
    VANILLA
        .binary_search_by_key(&path, |entry| &entry.id["minecraft:".len()..])
        .ok()
        .map(|index| &VANILLA[index])
}

pub fn max_level(id: &str) -> i32 {
    entry(id).map_or(5, |entry| entry.max_level)
}

pub fn item_for(id: &str) -> &'static str {
    entry(id).map_or("minecraft:enchanted_book", |entry| entry.item)
}

pub fn roman(level: i32) -> Cow<'static, str> {
    const ROMAN: [&str; 10] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    if (1..=10).contains(&level) {
        Cow::Borrowed(ROMAN[level as usize - 1])
    } else {
        Cow::Owned(level.to_string())
    }
}

/// Fallback for a registry entry whose translated description is unavailable.
pub fn name_of(path: &str) -> String {
    let mut name = String::new();
    for word in path.split('_').filter(|word| !word.is_empty()) {
        if !name.is_empty() {
            name.push(' ');
        }
        let mut letters = word.chars();
        if let Some(first) = letters.next() {
            name.extend(first.to_uppercase());
            name.push_str(letters.as_str());
        }
    }
    if name.is_empty() { path.into() } else { name }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_uses_enchantment_levels_and_safe_fallback_items() {
        for (id, max, item) in [
            ("minecraft:density", 5, "minecraft:mace"),
            ("mending", 1, "minecraft:diamond_pickaxe"),
            ("minecraft:sweeping", 3, "minecraft:diamond_sword"),
            ("mod:mending", 5, "minecraft:enchanted_book"),
        ] {
            assert_eq!(max_level(id), max);
            assert_eq!(item_for(id), item);
        }
        assert_eq!(name_of("_bane_of_arthropods"), "Bane Of Arthropods");
        assert_eq!(roman(4), "IV");
        assert_eq!(roman(11), "11");
    }
}
