//! Port of `punchy.client.access.TransformablePart`: the interface Java's
//! mixin adds to Minecraft's `ModelPart` — an explicit transform, a blended
//! grip transform, and a direct pose base (position, rotation and scale the
//! v2 pose is built over). In Horizon there is no `ModelPart` to extend;
//! the port is the data holder a Stage 3 part adapter keeps per part, with
//! the same getters/setters and the same "has a direct pose base" flag.

use crate::client::animation::data::mat4::Mat4;

/// The direct pose base: a part's own pose (x, y, z, xRot, yRot, zRot,
/// xScale, yScale, zScale) as the nine floats of Java's
/// `punchy$setDirectPoseBase`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DirectPoseBase {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub x_rot: f32,
    pub y_rot: f32,
    pub z_rot: f32,
    pub x_scale: f32,
    pub y_scale: f32,
    pub z_scale: f32,
}

/// A part's Punchy transform state (Java's mixin-added fields).
#[derive(Clone, Debug, Default)]
pub struct TransformablePart {
    explicit_transform: Option<Mat4>,
    blended_grip_transform: Option<Mat4>,
    direct_pose_base: Option<DirectPoseBase>,
}

impl TransformablePart {
    pub fn new() -> Self {
        Self::default()
    }

    /// Java's `punchy$setExplicitTransform` / `punchy$getExplicitTransform`.
    pub fn set_explicit_transform(&mut self, transform: Option<Mat4>) {
        self.explicit_transform = transform;
    }

    pub fn explicit_transform(&self) -> Option<Mat4> {
        self.explicit_transform
    }

    /// Java's `punchy$setBlendedGripTransform` /
    /// `punchy$getBlendedGripTransform`.
    pub fn set_blended_grip_transform(&mut self, transform: Option<Mat4>) {
        self.blended_grip_transform = transform;
    }

    pub fn blended_grip_transform(&self) -> Option<Mat4> {
        self.blended_grip_transform
    }

    /// Java's `punchy$setDirectPoseBase` (nine floats).
    #[allow(clippy::too_many_arguments)]
    pub fn set_direct_pose_base(
        &mut self,
        x: f32,
        y: f32,
        z: f32,
        x_rot: f32,
        y_rot: f32,
        z_rot: f32,
        x_scale: f32,
        y_scale: f32,
        z_scale: f32,
    ) {
        self.direct_pose_base = Some(DirectPoseBase {
            x,
            y,
            z,
            x_rot,
            y_rot,
            z_rot,
            x_scale,
            y_scale,
            z_scale,
        });
    }

    /// Java's `punchy$hasDirectPoseBase`.
    pub fn has_direct_pose_base(&self) -> bool {
        self.direct_pose_base.is_some()
    }

    /// The stored base, or the all-zero/identity-scale default Java's
    /// getters return field-by-field when no base was set (the mixin's
    /// fields default to 0, with scales the caller treats as 1 when unset —
    /// see STAGE2_NOTES.md).
    pub fn direct_pose_base(&self) -> Option<DirectPoseBase> {
        self.direct_pose_base
    }

    /// Java's `punchy$clearDirectPoseBase`.
    pub fn clear_direct_pose_base(&mut self) {
        self.direct_pose_base = None;
    }
}
