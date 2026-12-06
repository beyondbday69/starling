//! Port of `punchy.client.animation.data.Keyframe`: one timestamp's pose for
//! a bone, in both the v1 channels (position / rotation / scale) and the v2
//! channels (separate position and pre/post rotation) the loaders fill.

use super::math::{Quat, Vec3};
use super::vector_expression::VectorExpression;

/// One keyframe. Every channel is optional; an absent channel means the
/// keyframe does not touch that part of the pose.
#[derive(Clone, Debug, Default)]
pub struct Keyframe {
    pub time_stamp: f32,
    pub position: Option<Vec3>,
    pub rotation_euler: Option<Vec3>,
    pub rotation: Option<Quat>,
    pub scale: Option<Vec3>,
    pub interpolation: Option<String>,
    pub position_v2: Option<Vec3>,
    pub rotation_pre_euler_v2: Option<Vec3>,
    pub rotation_post_euler_v2: Option<Vec3>,
    pub position_expression: Option<VectorExpression>,
    pub rotation_expression: Option<VectorExpression>,
    pub scale_expression: Option<VectorExpression>,
    pub position_expression_v2: Option<VectorExpression>,
    pub rotation_pre_expression_v2: Option<VectorExpression>,
    pub rotation_post_expression_v2: Option<VectorExpression>,
}

impl Keyframe {
    /// The short constructor: v1 channels and an interpolation mode only.
    pub fn new(
        time_stamp: f32,
        position: Option<Vec3>,
        rotation_euler: Option<Vec3>,
        rotation: Option<Quat>,
        scale: Option<Vec3>,
        interpolation: Option<String>,
    ) -> Self {
        Self {
            time_stamp,
            position,
            rotation_euler,
            rotation,
            scale,
            interpolation,
            ..Self::default()
        }
    }

    /// The constructor with v1 expressions and no v2 channels.
    pub fn with_expressions(
        time_stamp: f32,
        position: Option<Vec3>,
        rotation_euler: Option<Vec3>,
        rotation: Option<Quat>,
        scale: Option<Vec3>,
        interpolation: Option<String>,
        position_expression: Option<VectorExpression>,
        rotation_expression: Option<VectorExpression>,
        scale_expression: Option<VectorExpression>,
    ) -> Self {
        Self {
            time_stamp,
            position,
            rotation_euler,
            rotation,
            scale,
            interpolation,
            position_expression,
            rotation_expression,
            scale_expression,
            ..Self::default()
        }
    }

    pub fn sampled_position(&self, anim_time_seconds: f32) -> Vec3 {
        sampled(
            self.position,
            &self.position_expression,
            anim_time_seconds,
            Vec3::ZERO,
        )
    }

    pub fn sampled_position_v2(&self, anim_time_seconds: f32) -> Vec3 {
        if self.position_v2.is_none() && self.position_expression_v2.is_none() {
            self.sampled_position(anim_time_seconds)
        } else {
            sampled(
                self.position_v2,
                &self.position_expression_v2,
                anim_time_seconds,
                Vec3::ZERO,
            )
        }
    }

    pub fn sampled_rotation_euler(&self, anim_time_seconds: f32) -> Vec3 {
        sampled(
            self.rotation_euler,
            &self.rotation_expression,
            anim_time_seconds,
            Vec3::ZERO,
        )
    }

    pub fn sampled_scale(&self, anim_time_seconds: f32) -> Vec3 {
        sampled(
            self.scale,
            &self.scale_expression,
            anim_time_seconds,
            Vec3::ONE,
        )
    }

    pub fn has_rotation_v2(&self) -> bool {
        self.rotation_pre_euler_v2.is_some() || self.rotation_post_euler_v2.is_some()
    }

    pub fn sampled_rotation_pre_euler_v2(&self, anim_time_seconds: f32) -> Option<Vec3> {
        if self.rotation_pre_euler_v2.is_none() && self.rotation_pre_expression_v2.is_none() {
            Some(self.sampled_rotation_euler(anim_time_seconds))
        } else {
            Some(sampled(
                self.rotation_pre_euler_v2,
                &self.rotation_pre_expression_v2,
                anim_time_seconds,
                Vec3::ZERO,
            ))
        }
    }

    pub fn sampled_rotation_post_euler_v2(&self, anim_time_seconds: f32) -> Option<Vec3> {
        if self.rotation_post_euler_v2.is_none() && self.rotation_post_expression_v2.is_none() {
            Some(self.sampled_rotation_euler(anim_time_seconds))
        } else {
            Some(sampled(
                self.rotation_post_euler_v2,
                &self.rotation_post_expression_v2,
                anim_time_seconds,
                Vec3::ZERO,
            ))
        }
    }
}

fn sampled(
    base: Option<Vec3>,
    expr: &Option<VectorExpression>,
    anim_time_seconds: f32,
    fallback: Vec3,
) -> Vec3 {
    let vector = base.unwrap_or(fallback);
    match expr {
        Some(expr) if expr.is_present() => expr.evaluate(Some(vector), anim_time_seconds),
        _ => vector,
    }
}
