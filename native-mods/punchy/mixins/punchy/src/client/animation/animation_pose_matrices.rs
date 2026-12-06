//! Port of `punchy.client.animation.AnimationPoseMatrices`: the matrix
//! recipes the render path builds a bone's pose from — the direct v2
//! matrix over a part's base pose, the v2 grip matrix, the legacy grip
//! matrix, and the TRS blend between two matrices.

use super::data::mat4::Mat4;
use super::data::math::{Quat, Vec3};

/// Java's `directV2`: translate by base+sample position, rotate Z then Y
/// then X by base rotation (radians) plus the sample's degrees, scale by
/// base×sample scale.
pub fn direct_v2(
    base_position: Vec3,
    base_rotation: Vec3,
    base_scale: Vec3,
    position: Vec3,
    rotation_degrees: Vec3,
    scale: Vec3,
) -> Mat4 {
    let rotation = Quat::rotation_zyx(
        base_rotation.z + rotation_degrees.z.to_radians(),
        base_rotation.y + rotation_degrees.y.to_radians(),
        base_rotation.x + rotation_degrees.x.to_radians(),
    );
    Mat4::from_trs(
        base_position.add(position),
        rotation,
        base_scale.mul_components(scale),
    )
}

/// Java's `v2Grip`: the item-grip matrix for v2 poses — the sampled
/// rotation conjugated by the fixed grip orientation
/// (rotateX(-90°) then rotateY(180°)), translation with the Java axis
/// shuffle `(-x, -z, -y)`.
pub fn v2_grip(position: Vec3, rotation_degrees: Vec3, total_scale: Vec3) -> Mat4 {
    let grip = Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), -std::f32::consts::FRAC_PI_2).mul(
        Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), std::f32::consts::PI),
    );
    let sampled = Quat::rotation_zyx(
        rotation_degrees.z.to_radians(),
        rotation_degrees.y.to_radians(),
        rotation_degrees.x.to_radians(),
    );
    let conjugated = grip.conjugate().mul(sampled).mul(grip);
    Mat4::from_trs(
        Vec3::new(-position.x, -position.z, -position.y),
        conjugated,
        total_scale,
    )
}

/// Java's `legacyGrip`: the grip matrix relative to a base matrix —
/// translation of `base⁻¹ · local`, the inverse of the local rotation, and
/// the local scale.
pub fn legacy_grip(base: Mat4, local: Mat4) -> Mat4 {
    let translation = base.invert().mul(local).get_translation();
    let rotation = local.get_rotation().conjugate();
    Mat4::from_trs(translation, rotation, local.get_scale())
}

/// Java's `blend`: interpolate translation and scale linearly and rotation
/// by slerp, with the progress clamped to 0..=1 (the endpoints return exact
/// copies of the inputs).
pub fn blend(from: Mat4, to: Mat4, progress: f32) -> Mat4 {
    let f = progress.clamp(0.0, 1.0);
    if f <= 0.0 {
        return from;
    }
    if f >= 1.0 {
        return to;
    }
    let translation = from.get_translation().lerp(to.get_translation(), f);
    let scale = from.get_scale().lerp(to.get_scale(), f);
    let rotation = from.get_rotation().slerp(to.get_rotation(), f);
    Mat4::from_trs(translation, rotation, scale)
}
