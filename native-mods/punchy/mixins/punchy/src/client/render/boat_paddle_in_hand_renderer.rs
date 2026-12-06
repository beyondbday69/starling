//! Port of `punchy.client.render.BoatPaddleInHandRenderer`: a
//! held boat paddle (the item form, from a boat mod or a broken
//! boat in Java's data) renders as a loose paddle — it swings on
//! the pendulum with a longer, lazier arc than the lantern's.

use super::pendulum_physics::PendulumPhysics;
use crate::client::animation::data::math::Vec3;

/// The loose paddle's motion.
#[derive(Clone, Copy, Debug)]
pub struct BoatPaddleInHandRenderer {
    pendulum: PendulumPhysics,
}

impl Default for BoatPaddleInHandRenderer {
    fn default() -> Self {
        Self {
            pendulum: PendulumPhysics::new(35.0, 4.0),
        }
    }
}

impl BoatPaddleInHandRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn step(&mut self, dt_seconds: f32, hand_acceleration: Vec3) {
        self.pendulum.step(dt_seconds, hand_acceleration);
    }

    pub fn rotation_degrees(&self) -> Vec3 {
        self.pendulum.rotation_degrees()
    }
}
