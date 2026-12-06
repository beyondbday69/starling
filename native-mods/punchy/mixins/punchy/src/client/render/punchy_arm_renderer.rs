//! Port of `punchy.client.render.PunchyArmRenderer`: the
//! first-person arm renderer — for one side, it takes the
//! engine's pose matrices for the arm chain (arm bone, grip bone)
//! and produces the part transforms the hand pass applies: the
//! arm's delta and the held item's delta (the grip chain composed
//! over the arm), each as a `TransformablePart` adapter holding
//! the pose, plus the view-space deltas from the bridge. The
//! arm's base pose comes from the geo model (bind world of the
//! arm bone, relative to its parent `body` bone, which the pose
//! pass treats as the chain root).

use super::render_pipelines_bridge;
use super::vanilla_hand::VanillaHand;
use crate::client::access::part_adapter::PartAdapter;
use crate::client::access::transformable_part::DirectPoseBase;
use crate::client::animation::data::mat4::Mat4;
use crate::client::model::simple_bedrock_geo::SimpleBedrockGeo;
use crate::client::renderer::layer::player_arm_model_layer::bones_for;
use crate::client::state::Arm;
use std::collections::HashMap;

/// One side's posed arm assembly for one frame.
#[derive(Clone, Debug)]
pub struct PosedArm {
    pub side: VanillaHand,
    /// The arm part (delta applied to the arm's vertices).
    pub arm_part: PartAdapter,
    /// The grip part (delta applied to the held item's vertices:
    /// the arm chain composed with the grip bone's pose).
    pub grip_part: PartAdapter,
    /// View-space delta for the arm's vertices.
    pub arm_delta_view: Mat4,
    /// View-space delta for the held item's vertices.
    pub grip_delta_view: Mat4,
}

impl PosedArm {
    /// Whether either delta actually moves anything.
    pub fn is_posed(&self) -> bool {
        !render_pipelines_bridge::is_identity_delta(self.arm_delta_view)
            || !render_pipelines_bridge::is_identity_delta(self.grip_delta_view)
    }
}

/// Pose one side's arm from the engine's pose matrices (by bone
/// name; missing bones are unposed). The chain composes
/// `arm · grip` for the item, as the geo hierarchy does
/// (`itemgrip` hangs under `item` under the arm bone; the `item`
/// bone carries no animation track, so the grip pose is the
/// chain's second factor).
pub fn pose_arm(geo: &SimpleBedrockGeo, poses: &HashMap<String, Mat4>, arm: Arm) -> PosedArm {
    let bones = bones_for(arm);
    let side = match arm {
        Arm::Left => VanillaHand::Left,
        Arm::Right => VanillaHand::Right,
    };
    let arm_pose = poses.get(bones.arm).copied();
    let grip_pose = poses.get(bones.grip).copied();

    let arm_base = geo.world_matrix(bones.arm);
    let mut arm_part = PartAdapter::new(arm_base, direct_base_of(geo, bones.arm));
    arm_part.apply_pose(arm_pose);

    // The grip part's base is its bind world; its explicit pose is
    // the chain composition (arm pose · grip pose) so its delta
    // moves the item with the whole chain.
    let grip_base = geo.world_matrix(bones.grip);
    let mut grip_part = PartAdapter::new(grip_base, direct_base_of(geo, bones.grip));
    let chain = match (arm_pose, grip_pose) {
        (Some(arm), Some(grip)) => Some(arm.mul(grip)),
        (Some(arm), None) => Some(arm),
        (None, Some(grip)) => Some(grip),
        (None, None) => None,
    };
    grip_part.apply_pose(chain);

    PosedArm {
        side,
        arm_delta_view: render_pipelines_bridge::to_view_delta(arm_part.delta()),
        grip_delta_view: render_pipelines_bridge::to_view_delta(grip_part.delta()),
        arm_part,
        grip_part,
    }
}

/// The `DirectPoseBase` of a geo bone: its pivot and base
/// rotation, unit scale — the nine floats of Java's pose base.
fn direct_base_of(geo: &SimpleBedrockGeo, bone_name: &str) -> DirectPoseBase {
    match geo.model.bone(bone_name) {
        Some(bone) => DirectPoseBase {
            x: bone.pivot.x,
            y: bone.pivot.y,
            z: bone.pivot.z,
            x_rot: bone.rotation.x.to_radians(),
            y_rot: bone.rotation.y.to_radians(),
            z_rot: bone.rotation.z.to_radians(),
            x_scale: 1.0,
            y_scale: 1.0,
            z_scale: 1.0,
        },
        None => DirectPoseBase {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            x_rot: 0.0,
            y_rot: 0.0,
            z_rot: 0.0,
            x_scale: 1.0,
            y_scale: 1.0,
            z_scale: 1.0,
        },
    }
}
