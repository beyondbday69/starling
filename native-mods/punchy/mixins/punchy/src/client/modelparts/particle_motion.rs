//! Port of `punchy.client.modelparts.ParticleMotion`: one
//! model-parts particle's motion — spawn at the emitter with
//! the spec's velocity (plus a spread jitter the caller
//! supplies), integrate with a slight upward drift for flames
//! and gravity for smoke, die at its life.

use crate::client::animation::data::math::Vec3;

/// One particle.
#[derive(Clone, Copy, Debug)]
pub struct ParticleMotion {
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
    pub life: f32,
    /// Upward acceleration (flames rise; smoke drifts).
    pub buoyancy: f32,
}

impl ParticleMotion {
    pub fn new(position: Vec3, velocity: Vec3, life: f32, buoyancy: f32) -> Self {
        Self {
            position,
            velocity,
            age: 0.0,
            life,
            buoyancy,
        }
    }

    /// Advance; returns false when the particle died.
    pub fn step(&mut self, dt_seconds: f32) -> bool {
        self.age += dt_seconds;
        if self.age >= self.life {
            return false;
        }
        self.velocity.y += self.buoyancy * dt_seconds;
        self.position = self.position.add(self.velocity.scale(dt_seconds));
        true
    }

    /// Life fraction remaining (1 → 0), for size/alpha curves.
    pub fn remaining(&self) -> f32 {
        (1.0 - self.age / self.life.max(1e-6)).clamp(0.0, 1.0)
    }
}
