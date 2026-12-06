//! Port of `punchy.client.modelparts.ParticleHandProjection`:
//! projecting a part's particle emitter into the hand pass —
//! the emitter's position is the bone's world position run
//! through the particle space transform; this module is the
//! position extraction the emitters share.

use super::particle_space_transform::to_particle_space;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::Vec3;

/// The emitter position (blocks, camera-relative) of a bone.
pub fn emitter_position(part_world: Mat4, bone_pivot: Vec3, camera: Vec3) -> Vec3 {
    to_particle_space(part_world, bone_pivot, camera).get_translation()
}
