//! The Stage 3 adapter for `TransformablePart` (Stage 2's data
//! holder): one adapter per rendered part. The engine's per-bone
//! pose matrix becomes the part's *explicit transform*; the
//! adapter also carries the part's base pose (its bind transform,
//! as a `DirectPoseBase`) and computes the part's **delta** — the
//! transform the render pass actually applies over the part's
//! vanilla pose, by the recipe Java's `CameraAnimationState`
//! uses for the camera part: `base⁻¹ · explicit`. An identity pose
//! (no clip, or a clip at its bind frame) yields an identity
//! delta, which the host pass treats as "leave the part alone".

use super::transformable_part::{DirectPoseBase, TransformablePart};
use crate::client::animation::data::mat4::Mat4;
use crate::client::animation::data::math::Quat;

/// One rendered part's Punchy state.
#[derive(Clone, Debug, Default)]
pub struct PartAdapter {
    pub part: TransformablePart,
    /// The part's bind-pose matrix (pivot + base rotation + scale),
    /// in the same space as the engine's pose matrices.
    pub base_matrix: Mat4,
}

impl PartAdapter {
    pub fn new(base_matrix: Mat4, base: DirectPoseBase) -> Self {
        let mut part = TransformablePart::new();
        part.set_direct_pose_base(
            base.x,
            base.y,
            base.z,
            base.x_rot,
            base.y_rot,
            base.z_rot,
            base.x_scale,
            base.y_scale,
            base.z_scale,
        );
        Self { part, base_matrix }
    }

    /// Feed the engine's pose matrix for this part's bone (None
    /// clears it — the part renders vanilla this frame).
    pub fn apply_pose(&mut self, pose: Option<Mat4>) {
        self.part.set_explicit_transform(pose);
    }

    /// The part's explicit transform composed over its bind pose:
    /// the full local matrix the part renders with, or the bind
    /// matrix itself when no pose applies.
    pub fn composed(&self) -> Mat4 {
        match self.part.explicit_transform() {
            Some(explicit) => self.base_matrix.mul(explicit),
            None => self.base_matrix,
        }
    }

    /// The delta over the vanilla pose: identity when unmoved.
    pub fn delta(&self) -> Mat4 {
        match self.part.explicit_transform() {
            Some(explicit) => explicit,
            None => Mat4::IDENTITY,
        }
    }

    /// Whether this part is being moved by a pose at all.
    pub fn is_posed(&self) -> bool {
        self.part.explicit_transform().is_some()
    }

    /// The grip transform the item in this part renders with: the
    /// blended grip when one was set (Java blends the grip during
    /// crossfades), else the composed matrix.
    pub fn grip_matrix(&self) -> Mat4 {
        self.part
            .blended_grip_transform()
            .unwrap_or_else(|| self.composed())
    }
}

/// The bind matrix of a part from its direct pose base: translate
/// to (x, y, z), rotate ZYX by the base rotation, scale — the
/// composition Java's `ModelPart` pose uses.
pub fn base_matrix_of(base: &DirectPoseBase) -> Mat4 {
    Mat4::from_trs(
        crate::client::animation::data::math::Vec3::new(base.x, base.y, base.z),
        Quat::rotation_zyx(base.z_rot, base.y_rot, base.x_rot),
        crate::client::animation::data::math::Vec3::new(base.x_scale, base.y_scale, base.z_scale),
    )
}
