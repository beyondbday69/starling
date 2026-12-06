//! Port of `punchy.client.render.CustomItemModelRenderer`: the
//! renderer for items with a custom (Bedrock) model — it asks
//! the Bedrock item system for the item's render pose and falls
//! back to the plain-texture path when the definition has no
//! geometry. The port is the dispatch and the pose composition;
//! the host submits the geometry.

use crate::client::bedrockitems::bedrock_item_renderer::{ItemRenderPose, render_pose};
use crate::client::bedrockitems::bedrock_item_system::BedrockItemSystem;
use crate::client::bedrockitems::plain_textures::{TextureMode, texture_mode};
use crate::client::state::Hand;

/// What the custom model path decided for one held item.
pub enum CustomItemRender {
    /// A Bedrock model pose to submit.
    Model(ItemRenderPose),
    /// Render the flat item with this texture (atlas path).
    Plain(String),
    /// Not a Bedrock item: the host renders vanilla.
    Vanilla,
}

/// Decide and compose one held item's custom render.
pub fn custom_item_render(
    system: &BedrockItemSystem,
    item_id: &str,
    custom_name: Option<&str>,
    hand: Hand,
    left: bool,
) -> CustomItemRender {
    let Some(definition) = system.definition_for(item_id, custom_name) else {
        return CustomItemRender::Vanilla;
    };
    match texture_mode(&definition.geo, &definition.texture) {
        TextureMode::Model => {
            let Some(geo) = system.geo_loader().get(&definition.geo) else {
                return CustomItemRender::Vanilla;
            };
            CustomItemRender::Model(render_pose(
                definition,
                geo,
                system.manager(),
                system.animation_loader(),
                hand,
                left,
            ))
        }
        TextureMode::Plain => CustomItemRender::Plain(
            crate::client::bedrockitems::plain_textures::atlas_path(&definition.texture),
        ),
        TextureMode::Vanilla => CustomItemRender::Vanilla,
    }
}
