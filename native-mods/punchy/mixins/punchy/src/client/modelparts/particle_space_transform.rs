//! Port of `punchy.client.modelparts.ParticleSpaceTransform`:
//! the transform from a part's local space to the world the
//! particles live in — the part's world matrix, converted from
//! Bedrock units to blocks and rebased to the camera (the host
//! renders particles camera-relative, like the hand pass).

use super::util::model_part_math::about_pivot;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::Vec3;

/// Convert a part's world matrix (Bedrock units, world origin)
/// into particle space (blocks, camera-relative): scale the
/// translation by 1/16 and move the origin to the camera.
pub fn to_particle_space(part_world: Mat4, bone_pivot: Vec3, camera: Vec3) -> Mat4 {
    let posed = about_pivot(part_world, bone_pivot);
    let t = posed.get_translation();
    let translation = Vec3::new(
        t.x / 16.0 - camera.x,
        t.y / 16.0 - camera.y,
        t.z / 16.0 - camera.z,
    );
    Mat4::from_trs(translation, posed.get_rotation(), posed.get_scale())
}
