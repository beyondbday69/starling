//! Port of `punchy.client.render.FishingLineAttachment`: where
//! the fishing line attaches on the posed rod — the rod's tip
//! bone position under the current grip pose, so the line
//! follows the animated rod instead of the vanilla tip. The
//! attachment is the grip chain applied to the rod tip's rest
//! offset.

use super::render_pipelines_bridge::transform_point;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::Vec3;

/// The rod tip's rest offset from the grip origin, in blocks
/// (a fishing rod is ~1 block long in hand, angled up-forward;
/// the tip sits up and forward of the grip).
pub const ROD_TIP_REST: Vec3 = Vec3::new(0.0, 0.55, -0.85);

/// The line attachment point under a grip delta (view space).
pub fn attachment_point(grip_delta_view: Mat4) -> Vec3 {
    transform_point(grip_delta_view, ROD_TIP_REST)
}
