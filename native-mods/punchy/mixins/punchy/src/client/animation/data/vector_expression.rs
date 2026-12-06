//! Port of `punchy.client.animation.data.VectorExpression`: one optional
//! expression per component, over a base vector.

use super::animation_expression::AnimationExpression;
use super::math::Vec3;

/// A vector whose components may each be driven by an expression.
#[derive(Clone, Debug, Default)]
pub struct VectorExpression {
    pub x: Option<AnimationExpression>,
    pub y: Option<AnimationExpression>,
    pub z: Option<AnimationExpression>,
}

impl VectorExpression {
    pub fn new(
        x: Option<AnimationExpression>,
        y: Option<AnimationExpression>,
        z: Option<AnimationExpression>,
    ) -> Self {
        Self { x, y, z }
    }

    pub fn is_present(&self) -> bool {
        self.x.is_some() || self.y.is_some() || self.z.is_some()
    }

    /// Evaluates the present components over `base` (zero when `None`),
    /// leaving the others at the base's values.
    pub fn evaluate(&self, base: Option<Vec3>, anim_time_seconds: f32) -> Vec3 {
        let mut vector = base.unwrap_or_default();
        let t = f64::from(anim_time_seconds);
        if let Some(x) = &self.x {
            vector.x = x.evaluate(t) as f32;
        }
        if let Some(y) = &self.y {
            vector.y = y.evaluate(t) as f32;
        }
        if let Some(z) = &self.z {
            vector.z = z.evaluate(t) as f32;
        }
        vector
    }
}
