//! Port of `punchy.client.render.ChestInHandRenderer`: a held
//! chest renders as its block-entity model on the grip chain,
//! scaled by the proxy tuning, with the lid bone opened by the
//! context's lid angle. The port computes the two bone poses
//! (base follows the grip; lid adds its hinge on x).

use super::chest_in_hand_context::ChestInHandContext;
use super::chest_proxy_tuning::ChestProxyTuning;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};
use std::collections::HashMap;

/// The chest proxy's bone poses for one frame.
pub fn chest_bone_poses(
    context: &ChestInHandContext,
    grip_delta_view: Mat4,
) -> HashMap<String, Mat4> {
    let scale = Mat4::scaling(Vec3::splat(ChestProxyTuning::SCALE));
    let base = grip_delta_view.mul(scale);
    let lid_rotation =
        Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), -context.lid.angle.to_radians());
    let lid = base.mul(Mat4::from_trs(Vec3::ZERO, lid_rotation, Vec3::ONE));
    HashMap::from([
        (ChestProxyTuning::BASE_BONE.to_string(), base),
        (ChestProxyTuning::LID_BONE.to_string(), lid),
    ])
}
