//! Port of `punchy.client.render.RenderPipelinesBridge`: the
//! conversion between the animation space the engine produces
//! (Bedrock units, Bedrock axes) and the view space the host's
//! first-person pass builds in (blocks, Java pose-stack axes).
//! A bone delta in animation space becomes a view-space delta by
//! scaling translations by 1/16 and conjugating by the fixed
//! axis change between the two spaces — the same conversion the
//! camera recipe (see `camera_animation_state`) applies to the
//! camera bone, generalised to every part: Bedrock +x is the
//! view's −x, and the y/z rotation components swap with signs.

use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};

/// Bedrock units per block.
pub const UNITS_PER_BLOCK: f32 = 16.0;

/// Convert one bone's pose matrix (animation space, relative to
/// the bone's bind pose) into a view-space delta matrix.
pub fn to_view_delta(pose: Mat4) -> Mat4 {
    let mut translation = pose.get_translation().scale(1.0 / UNITS_PER_BLOCK);
    translation.x = -translation.x;
    let euler = super::camera_animation_state::quat_to_zyx(pose.get_rotation());
    let angles = Vec3::new(-euler.x, -euler.z, -euler.y);
    let rotation = Quat::rotation_zyx(angles.z, angles.y, angles.x);
    Mat4::from_trs(translation, rotation, pose.get_scale())
}

/// Whether a view-space delta is (numerically) the identity — the
/// host pass skips identity deltas entirely, so an unanimated
/// hand renders byte-identical vanilla geometry.
pub fn is_identity_delta(matrix: Mat4) -> bool {
    let t = matrix.get_translation();
    if t.x.abs() > 1e-5 || t.y.abs() > 1e-5 || t.z.abs() > 1e-5 {
        return false;
    }
    let q = matrix.get_rotation();
    (q.w.abs() - 1.0).abs() <= 1e-5 && q.x.abs() <= 1e-3 && q.y.abs() <= 1e-3 && q.z.abs() <= 1e-3
}

/// Apply a view-space delta to a point already in view space
/// (the host pass's per-vertex operation for positions).
pub fn transform_point(matrix: Mat4, point: Vec3) -> Vec3 {
    let m = &matrix.m;
    Vec3::new(
        m[0] * point.x + m[4] * point.y + m[8] * point.z + m[12],
        m[1] * point.x + m[5] * point.y + m[9] * point.z + m[13],
        m[2] * point.x + m[6] * point.y + m[10] * point.z + m[14],
    )
}

/// Apply only the rotation of a view-space delta to a direction
/// (the host pass's per-vertex operation for normals).
pub fn transform_direction(matrix: Mat4, direction: Vec3) -> Vec3 {
    let m = &matrix.m;
    Vec3::new(
        m[0] * direction.x + m[4] * direction.y + m[8] * direction.z,
        m[1] * direction.x + m[5] * direction.y + m[9] * direction.z,
        m[2] * direction.x + m[6] * direction.y + m[10] * direction.z,
    )
}
