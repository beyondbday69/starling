//! Port of `punchy.client.glow.GlowCamera`: the glow pass's
//! camera — the glow overlay renders in the same view space as
//! the hand, with the camera animation's shake applied, so the
//! overlay tracks the animated hand exactly. The camera here is
//! the frame's `CameraPose`, reused (the glow pass adds no
//! camera motion of its own).

use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::Vec3;
use crate::client::render::camera_animation_state::CameraPose;

/// The glow pass view delta: the camera pose as a view-space
/// matrix (its offset/rotation are already converted).
pub fn glow_view_delta(camera: &CameraPose) -> Mat4 {
    Mat4::from_trs(camera.offset, camera.rotation, Vec3::ONE)
}
