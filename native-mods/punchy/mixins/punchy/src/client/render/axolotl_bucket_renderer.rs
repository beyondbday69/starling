//! Port of `punchy.client.render.AxolotlBucketRenderer`: the
//! axolotl bucket's dedicated renderer — the bucket on the grip
//! chain, the axolotl inside posed by the creature animator
//! (its tilt and tail wag), the fluid surface counter-tilted by
//! the fluid tuning. The port computes the three poses.

use super::creature_bucket_animator::CreatureBucketAnimator;
use super::fluid_proxy_tuning::FluidProxyTuning;
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::{Quat, Vec3};
use std::collections::HashMap;

/// The axolotl bucket's bone poses for one frame.
pub fn axolotl_bucket_poses(
    animator: &CreatureBucketAnimator,
    grip_delta_view: Mat4,
) -> HashMap<String, Mat4> {
    let (rotation, scale) = animator.creature_transform("axolotl_bucket");
    let creature = grip_delta_view.mul(Mat4::from_trs(
        Vec3::ZERO,
        Quat::rotation_zyx(
            rotation.z.to_radians(),
            rotation.y.to_radians(),
            rotation.x.to_radians(),
        ),
        Vec3::splat(scale),
    ));
    // The fluid surface stays near-level: counter the creature's
    // tilt by the damping factor.
    let surface = grip_delta_view.mul(Mat4::from_trs(
        Vec3::ZERO,
        Quat::rotation_zyx(
            -rotation.z.to_radians() * FluidProxyTuning::SURFACE_DAMPING,
            0.0,
            -rotation.x.to_radians() * FluidProxyTuning::SURFACE_DAMPING,
        ),
        Vec3::ONE,
    ));
    HashMap::from([
        ("bucket".to_string(), grip_delta_view),
        ("creature".to_string(), creature),
        ("fluid".to_string(), surface),
    ])
}
