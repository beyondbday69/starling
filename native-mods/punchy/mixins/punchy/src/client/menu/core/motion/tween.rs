//! Port of `punchy.client.menu.core.motion.Tween`: a timed
//! interpolation between two values.

use super::easing::Easing;

/// A scalar tween.
#[derive(Clone, Copy, Debug)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub duration: f32,
    pub easing: Easing,
}

impl Tween {
    pub fn new(from: f32, to: f32, duration: f32) -> Self {
        Self {
            from,
            to,
            duration,
            easing: Easing::OutCubic,
        }
    }

    pub fn at(&self, t: f32) -> f32 {
        if self.duration <= 0.0 {
            return self.to;
        }
        let k = self.easing.apply(t / self.duration);
        self.from + (self.to - self.from) * k
    }

    pub fn finished(&self, t: f32) -> bool {
        t >= self.duration
    }
}
