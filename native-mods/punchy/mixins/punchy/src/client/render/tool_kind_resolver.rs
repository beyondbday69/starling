//! Port of `punchy.client.render.ToolKindResolver`: classify a
//! held stack into the tool kind whose animations and tunings
//! apply. Java classifies by item class and tags; the snapshot
//! layer sees registry ids, so the port classifies by id — the
//! same checks in the same order, expressed over item names
//! (suffix rules stand in for the item classes: every vanilla
//! sword is `*_sword`, and so on).

use crate::client::renderer::layer::vanilla_first_person_item_layer::ToolKind;

/// Resolve a held item's kind from its registry id. `fallback`
/// is returned for items no rule claims (Java returns the
/// caller's fallback kind the same way).
pub fn resolve_item_kind(item_id: &str, fallback: ToolKind) -> ToolKind {
    let name = item_id.rsplit(':').next().unwrap_or(item_id);
    if name.is_empty() {
        return ToolKind::EmptyHand;
    }
    if name.ends_with("_sword") {
        return ToolKind::Sword;
    }
    if name.ends_with("_axe") {
        return ToolKind::Axe;
    }
    if name.ends_with("_pickaxe") {
        return ToolKind::Pickaxe;
    }
    if name.ends_with("_shovel") {
        return ToolKind::Shovel;
    }
    if name.ends_with("_hoe") {
        return ToolKind::Hoe;
    }
    if name.ends_with("_spear") || name == "spear" {
        return ToolKind::Spear;
    }
    if name == "lantern" || name == "soul_lantern" {
        return ToolKind::Lantern;
    }
    if is_creature_bucket(name) {
        return ToolKind::CreatureBucket;
    }
    if name.contains("bucket") {
        return ToolKind::Bucket;
    }
    if name.contains("minecart") {
        return ToolKind::Minecart;
    }
    if name.contains("boat") {
        return ToolKind::Boat;
    }
    if name == "bow" {
        return ToolKind::Bow;
    }
    if name == "arrow" || name == "tipped_arrow" || name == "spectral_arrow" {
        return ToolKind::Arrow;
    }
    if name == "crossbow" {
        return ToolKind::Crossbow;
    }
    if name == "shield" {
        return ToolKind::Shield;
    }
    if name == "fishing_rod" {
        return ToolKind::FishingRod;
    }
    if name == "trident" {
        return ToolKind::Trident;
    }
    if name == "spyglass" {
        return ToolKind::Spyglass;
    }
    if name == "flint_and_steel" || name == "fire_charge" {
        return ToolKind::Flint;
    }
    if name == "mace" {
        return ToolKind::Mace;
    }
    if name == "torch" || name == "soul_torch" || name == "redstone_torch" {
        return ToolKind::Torch;
    }
    if name == "chest" || name == "ender_chest" || name == "trapped_chest" {
        return ToolKind::Chest;
    }
    if name.ends_with("_button") || name.contains("pressure_plate") {
        return ToolKind::ButtonPlate;
    }
    if is_redstone_component(name) {
        return ToolKind::Redstone;
    }
    if is_block_like(name) {
        return ToolKind::Block;
    }
    fallback
}

/// Java's creature-bucket item set.
fn is_creature_bucket(name: &str) -> bool {
    matches!(
        name,
        "axolotl_bucket"
            | "tropical_fish_bucket"
            | "pufferfish_bucket"
            | "cod_bucket"
            | "salmon_bucket"
            | "tadpole_bucket"
    )
}

/// Java's redstone-component item set.
fn is_redstone_component(name: &str) -> bool {
    matches!(
        name,
        "redstone"
            | "redstone_block"
            | "redstone_torch"
            | "repeater"
            | "comparator"
            | "redstone_lamp"
            | "observer"
            | "lever"
            | "dispenser"
            | "dropper"
            | "note_block"
            | "daylight_detector"
            | "tripwire_hook"
            | "target"
            | "hopper"
            | "piston"
            | "sticky_piston"
            | "powered_rail"
            | "detector_rail"
            | "activator_rail"
            | "sculk_sensor"
            | "calibrated_sculk_sensor"
    )
}

/// A rough block-item test by name (Java asks the item's class;
/// the id-level stand-in is the block-name list the tuning table
/// uses — unknown items fall to the caller's fallback anyway).
fn is_block_like(name: &str) -> bool {
    matches!(
        name,
        "stone"
            | "dirt"
            | "grass_block"
            | "cobblestone"
            | "sand"
            | "gravel"
            | "oak_log"
            | "oak_planks"
            | "glass"
            | "tnt"
            | "bookshelf"
            | "bedrock"
            | "obsidian"
    ) || name.ends_with("_planks")
        || name.ends_with("_log")
        || name.ends_with("_wool")
        || name.ends_with("_concrete")
        || name.ends_with("_terracotta")
        || name.ends_with("_stone")
        || name.ends_with("_bricks")
}
