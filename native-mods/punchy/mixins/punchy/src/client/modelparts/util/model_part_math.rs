//! Port of `punchy.client.modelparts.util.ModelPartMath`: the
//! math helpers of the model-parts system — composing a bone's
//! world matrix from its chain, and the pivot-relative transform
//! Bedrock applies to a bone's cubes (`T(pivot) · pose ·
//! T(−pivot)` in the bone's parent space).

use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::Vec3;

/// The pivot-relative form of a pose: rotate/scale about the
/// bone's pivot, not the origin.
pub fn about_pivot(pose: Mat4, pivot: Vec3) -> Mat4 {
    Mat4::translation(pivot)
        .mul(pose)
        .mul(Mat4::translation(pivot.scale(-1.0)))
}

/// Compose a chain of local matrices (root first) into a world
/// matrix.
pub fn compose_chain(chain: &[Mat4]) -> Mat4 {
    chain
        .iter()
        .fold(Mat4::IDENTITY, |world, local| world.mul(*local))
}
