//! Port of `punchy.client.render.MinecartInHandRenderer`: a
//! held minecart renders through its proxy — the cart model on
//! the grip chain with its wheels spun by the context's phase
//! and its cargo variant's block on top. The port computes the
//! cart and wheel poses (the host owns the cart model).

use super::minecart_in_hand_context::MinecartInHandContext;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};
use std::collections::HashMap;

/// The minecart proxy's bone poses for one frame.
pub fn minecart_bone_poses(
    context: &MinecartInHandContext,
    grip_delta_view: Mat4,
) -> HashMap<String, Mat4> {
    let wheel = grip_delta_view.mul(Mat4::from_trs(
        Vec3::ZERO,
        Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), context.wheel_phase),
        Vec3::ONE,
    ));
    HashMap::from([
        ("cart".to_string(), grip_delta_view),
        ("wheel_front".to_string(), wheel),
        ("wheel_back".to_string(), wheel),
    ])
}
