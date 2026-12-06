//! Port of `punchy.client.render.BoatInHandRenderer`: renders a
//! held boat through its proxy — the boat model posed by the
//! grip chain, its paddles swung by the context's rowing phase
//! and its lid by the lid physics. The port computes the proxy's
//! per-bone pose (the host submits the boat model, which it owns
//! as a block-entity-style model).

use super::boat_in_hand_context::BoatInHandContext;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};
use std::collections::HashMap;

/// The boat proxy's bone poses for one frame: the hull follows
/// the grip delta; the paddles add their swing on z.
pub fn boat_bone_poses(
    context: &BoatInHandContext,
    grip_delta_view: Mat4,
) -> HashMap<String, Mat4> {
    let mut poses = HashMap::new();
    poses.insert("hull".to_string(), grip_delta_view);
    let swing = Quat::from_axis_angle(
        Vec3::new(0.0, 0.0, 1.0),
        context.paddle_degrees().to_radians(),
    );
    let paddle = grip_delta_view.mul(Mat4::from_trs(Vec3::ZERO, swing, Vec3::ONE));
    poses.insert(
        super::paddle_proxy_tuning::PaddleProxyTuning::LEFT_PADDLE_BONE.to_string(),
        paddle,
    );
    poses.insert(
        super::paddle_proxy_tuning::PaddleProxyTuning::RIGHT_PADDLE_BONE.to_string(),
        paddle,
    );
    poses
}
