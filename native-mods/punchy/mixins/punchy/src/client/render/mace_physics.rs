//! Port of `punchy.client.render.MacePhysics`: the mace's
//! in-hand physics — the head lags behind the hand on a stiff
//! spring while held, and a smash (a falling attack) drives the
//! head's extra pitch. Modelled as the same spring pair Java
//! integrates, fed by the hand's acceleration and the player's
//! fall speed.

use super::pendulum_physics::PendulumPhysics;
use crate::client::animation::data::math::Vec3;

/// The mace head's lag state.
#[derive(Clone, Copy, Debug)]
pub struct MacePhysics {
    pendulum: PendulumPhysics,
    /// Extra pitch from a smash fall, degrees, decaying.
    pub smash_pitch: f32,
}

impl Default for MacePhysics {
    fn default() -> Self {
        Self {
            pendulum: PendulumPhysics::new(120.0, 10.0),
            smash_pitch: 0.0,
        }
    }
}

impl MacePhysics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn step(&mut self, dt_seconds: f32, hand_acceleration: Vec3, fall_speed: f32) {
        self.pendulum.step(dt_seconds, hand_acceleration);
        // A fast fall charges the smash pitch; it bleeds off in
        // about half a second once the fall ends.
        if fall_speed < -0.5 {
            self.smash_pitch = (self.smash_pitch + (-fall_speed) * 6.0).min(35.0);
        } else {
            self.smash_pitch = (self.smash_pitch - dt_seconds * 70.0).max(0.0);
        }
    }

    pub fn rotation_degrees(&self) -> Vec3 {
        let base = self.pendulum.rotation_degrees();
        Vec3::new(base.x + self.smash_pitch, base.y, base.z)
    }
}
