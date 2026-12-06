//! Port of `punchy.client.render.AxolotlPhysics`: the vanilla
//! (non-Bedrock) axolotl bucket's wiggle — the bucket tilts on
//! the pendulum and the axolotl's tail wags with a phase that
//! speeds up while the hand moves. The Bedrock-defined axolotl
//! uses `bedrockitems`' own machine; this is the plain bucket's.

use super::pendulum_physics::PendulumPhysics;
use crate::client::animation::data::math::Vec3;

/// The plain axolotl bucket's motion state.
#[derive(Clone, Copy, Debug)]
pub struct AxolotlPhysics {
    pendulum: PendulumPhysics,
    /// Tail wag phase, radians.
    pub tail_phase: f32,
}

impl Default for AxolotlPhysics {
    fn default() -> Self {
        Self {
            pendulum: PendulumPhysics::new(50.0, 5.0),
            tail_phase: 0.0,
        }
    }
}

impl AxolotlPhysics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn step(&mut self, dt_seconds: f32, hand_acceleration: Vec3, moving: bool) {
        self.pendulum.step(dt_seconds, hand_acceleration);
        self.tail_phase += dt_seconds * if moving { 9.0 } else { 3.0 };
    }

    /// Bucket tilt (from the pendulum) plus tail wag on z.
    pub fn rotation_degrees(&self) -> Vec3 {
        let base = self.pendulum.rotation_degrees();
        Vec3::new(base.x, base.y, base.z + (self.tail_phase).sin() * 5.0)
    }
}
