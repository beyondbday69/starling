//! Port of `punchy.client.fixes.TagKinds`: classifying an item
//! by its tags when the id rules don't claim it — the tag
//! families Java checks (swords, axes, hoes…) as the fallback
//! of `ToolKindResolver`. The host's item tags aren't exposed
//! to native mods, so the glue passes the stack's tag list when
//! it has one; with none, this simply claims nothing.

use crate::client::renderer::layer::vanilla_first_person_item_layer::ToolKind;

/// The kind a tag list claims, in Java's check order.
pub fn kind_from_tags(tags: &[String]) -> Option<ToolKind> {
    let has = |needle: &str| tags.iter().any(|tag| tag == needle);
    if has("minecraft:swords") || has("c:tools/sword") {
        Some(ToolKind::Sword)
    } else if has("minecraft:axes") || has("c:tools/axe") {
        Some(ToolKind::Axe)
    } else if has("minecraft:pickaxes") {
        Some(ToolKind::Pickaxe)
    } else if has("minecraft:shovels") {
        Some(ToolKind::Shovel)
    } else if has("minecraft:hoes") {
        Some(ToolKind::Hoe)
    } else if has("minecraft:spears") {
        Some(ToolKind::Spear)
    } else {
        None
    }
}
