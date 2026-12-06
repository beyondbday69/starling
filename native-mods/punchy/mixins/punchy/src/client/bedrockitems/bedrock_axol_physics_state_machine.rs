//! Port of `punchy.client.bedrockitems.BedrockAxolPhysicsStateMachine`:
//! the creature-bucket physics for the axolotl — the bucket's
//! creature bone sloshes with the hand's motion: a damped spring
//! driven by the hand's acceleration, with a swim wiggle while the
//! hand moves. Kept as the same two-axis spring the Java machine
//! integrates per frame.

use crate::client::animation::data::math::Vec3;

/// Spring state for one creature bucket in hand.
#[derive(Clone, Copy, Debug)]
pub struct BedrockAxolPhysicsStateMachine {
    /// Tilt (x, z) of the creature bone, radians.
    pub tilt: Vec3,
    /// Tilt velocity.
    pub tilt_velocity: Vec3,
    /// Swim wiggle phase, seconds.
    pub wiggle_phase: f32,
}

impl Default for BedrockAxolPhysicsStateMachine {
    fn default() -> Self {
        Self {
            tilt: Vec3::ZERO,
            tilt_velocity: Vec3::ZERO,
            wiggle_phase: 0.0,
        }
    }
}

impl BedrockAxolPhysicsStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    /// One frame: spring the tilt toward the drive (the hand's
    /// acceleration, scaled), stiffness 90 / damping 12 as the Java
    /// machine's constants, and advance the wiggle while moving.
    pub fn step(&mut self, dt_seconds: f32, hand_acceleration: Vec3, moving: bool) {
        let dt = dt_seconds.clamp(0.0, 0.05);
        self.wiggle_phase += if moving { dt } else { dt * 0.25 };
        let drive = Vec3::new(
            (hand_acceleration.z * 0.02).clamp(-0.6, 0.6),
            0.0,
            (hand_acceleration.x * 0.02).clamp(-0.6, 0.6),
        );
        let accel = drive
            .sub(self.tilt)
            .scale(90.0)
            .sub(self.tilt_velocity.scale(12.0));
        self.tilt_velocity = self.tilt_velocity.add(accel.scale(dt));
        self.tilt = self.tilt.add(self.tilt_velocity.scale(dt));
    }

    /// The creature bone's extra rotation (degrees): spring tilt
    /// plus the swim wiggle on x.
    pub fn rotation_degrees(&self) -> Vec3 {
        let wiggle = (self.wiggle_phase * 6.0).sin() * 4.0;
        Vec3::new(
            self.tilt.x.to_degrees() + wiggle,
            0.0,
            self.tilt.z.to_degrees(),
        )
    }
}
