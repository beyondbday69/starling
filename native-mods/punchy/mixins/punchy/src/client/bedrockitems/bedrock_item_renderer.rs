//! Port of `punchy.client.bedrockitems.BedrockItemRenderer`: the
//! render decision for a held Bedrock item — given the definition,
//! its geometry and the hand's item state, produce the per-bone
//! world matrices the host renderer applies (bind pose composed
//! with the playing clip's pose, then the definition's display
//! transform for the hand's context). The host owns the actual
//! geometry submission; this is the matrix pass, exactly the part
//! Java's renderer computes before it submits.

use super::bedrock_item_animation_manager::BedrockItemAnimationManager;
use super::bedrock_item_definition::BedrockItemDefinition;
use super::bedrock_item_geo_model::BedrockItemGeoModel;
use crate::client::animation::data::mat4::Mat4;
use crate::client::state::Hand;
use std::collections::HashMap;

/// The matrices for one held Bedrock item, by bone name.
#[derive(Clone, Debug, Default)]
pub struct ItemRenderPose {
    pub bones: HashMap<String, Mat4>,
    /// The definition's emission per bone (the renderer brightens
    /// these bones' light).
    pub emission: HashMap<String, f32>,
}

impl ItemRenderPose {
    pub fn is_empty(&self) -> bool {
        self.bones.is_empty()
    }
}

/// Compose the render pose: display transform · (bind world ·
/// clip pose) per bone. The clip pose is local (relative to the
/// bone's pivot), so it is applied inside the bind world, as
/// Bedrock composes animated bones.
pub fn render_pose(
    definition: &BedrockItemDefinition,
    geo: &BedrockItemGeoModel,
    manager: &BedrockItemAnimationManager,
    loader: &super::bedrock_item_animation_loader::BedrockItemAnimationLoader,
    hand: Hand,
    left: bool,
) -> ItemRenderPose {
    let context = if left {
        "firstperson_lefthand"
    } else {
        "firstperson_righthand"
    };
    let display = definition.display.transform(context).matrix();
    let clip_pose = manager.pose(hand, loader);
    let mut bones = HashMap::new();
    for bone in &geo.model.bones {
        let bind = geo.world_matrix(&bone.name);
        let local = clip_pose.get(&bone.name).copied().unwrap_or(Mat4::IDENTITY);
        bones.insert(bone.name.clone(), display.mul(bind.mul(local)));
    }
    ItemRenderPose {
        bones,
        emission: definition.bone_emission.clone(),
    }
}
