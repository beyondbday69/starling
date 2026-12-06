//! Port of `punchy.client.render.SlimeInHandPhysics`: a slime
//! block/ball in hand squashes and stretches with hand motion —
//! a volume-preserving scale spring: vertical squash drives the
//! horizontal bulge, scaled by the definition's
//! `fall_slime_percent` where a definition provides it.

use crate::client::animation::data::math::Vec3;

/// The slime's squash spring.
#[derive(Clone, Copy, Debug)]
pub struct SlimeInHandPhysics {
    /// Squash amount (−1..1): positive = squashed flat.
    pub squash: f32,
    pub velocity: f32,
}

impl Default for SlimeInHandPhysics {
    fn default() -> Self {
        Self {
            squash: 0.0,
            velocity: 0.0,
        }
    }
}

impl SlimeInHandPhysics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn step(&mut self, dt_seconds: f32, hand_acceleration_y: f32, slime_percent: f32) {
        let dt = dt_seconds.clamp(0.0, 0.05);
        let drive = (hand_acceleration_y * 0.05).clamp(-1.0, 1.0) * (slime_percent / 100.0);
        // Jiggle spring: stiffness 180, damping 6 — underdamped.
        let accel = drive * 40.0 - 180.0 * self.squash - 6.0 * self.velocity;
        self.velocity += accel * dt;
        self.squash = (self.squash + self.velocity * dt).clamp(-0.6, 0.6);
    }

    /// Volume-preserving scale: y squashes, x/z bulge to match.
    pub fn scale(&self) -> Vec3 {
        let y = 1.0 - self.squash * 0.5;
        let xz = 1.0 / y.sqrt().max(0.5);
        Vec3::new(xz, y, xz)
    }
}
