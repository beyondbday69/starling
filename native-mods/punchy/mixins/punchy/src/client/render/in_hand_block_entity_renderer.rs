//! Port of `punchy.client.render.InHandBlockEntityRenderer`:
//! items that are block entities in the world (chests, bells,
//! heads, banners…) render in hand through their block-entity
//! model at a reduced scale, on the grip chain. The port is the
//! dispatch — which items take this path and at what scale;
//! the host owns the block-entity models.

use crate::client::renderer::layer::vanilla_first_person_item_layer::ToolKind;

/// Whether an item renders as a block entity in hand, and its
/// scale (of a full block), or None for the normal item path.
pub fn block_entity_render(item_id: &str, kind: ToolKind) -> Option<f32> {
    let name = item_id.rsplit(':').next().unwrap_or(item_id);
    if kind == ToolKind::Chest {
        return Some(super::chest_proxy_tuning::ChestProxyTuning::SCALE);
    }
    match name {
        "bell" => Some(0.5),
        "conduit" => Some(0.45),
        n if n.ends_with("_head") || n.ends_with("_skull") => Some(0.55),
        n if n.ends_with("_banner") => Some(0.4),
        n if n.ends_with("_bed") => Some(0.3),
        "decorated_pot" => Some(0.45),
        "shulker_box" => Some(0.42),
        n if n.contains("shulker_box") => Some(0.42),
        _ => None,
    }
}
