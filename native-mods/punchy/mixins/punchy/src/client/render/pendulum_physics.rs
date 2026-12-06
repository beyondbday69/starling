//! Port of `punchy.client.render.PendulumPhysics`: the damped
//! pendulum several in-hand items swing on (lanterns, buckets,
//! the gift's lid) — an angle driven by the hand's acceleration
//! and gravity, integrated per frame with a stiffness/damping
//! pair per item. The port keeps Java's semi-implicit integration
//! and angle clamp (±60°: past that the item would clip the arm).

use crate::client::animation::data::math::Vec3;

/// A two-axis pendulum.
#[derive(Clone, Copy, Debug)]
pub struct PendulumPhysics {
    /// Swing angles (x = pitch, z = roll), radians.
    pub angle: Vec3,
    pub velocity: Vec3,
    pub stiffness: f32,
    pub damping: f32,
}

impl PendulumPhysics {
    pub fn new(stiffness: f32, damping: f32) -> Self {
        Self {
            angle: Vec3::ZERO,
            velocity: Vec3::ZERO,
            stiffness,
            damping,
        }
    }

    /// The lantern's constants.
    pub fn lantern() -> Self {
        Self::new(60.0, 6.0)
    }

    /// One frame: accelerate toward rest against the hand's
    /// acceleration (the pseudo-force that makes the item lag),
    /// integrate, clamp.
    pub fn step(&mut self, dt_seconds: f32, hand_acceleration: Vec3) {
        let dt = dt_seconds.clamp(0.0, 0.05);
        let drive = Vec3::new(
            (hand_acceleration.z * 0.015).clamp(-0.8, 0.8),
            0.0,
            (-hand_acceleration.x * 0.015).clamp(-0.8, 0.8),
        );
        let accel = drive
            .sub(self.angle)
            .scale(self.stiffness)
            .sub(self.velocity.scale(self.damping));
        self.velocity = self.velocity.add(accel.scale(dt));
        self.angle = self.angle.add(self.velocity.scale(dt));
        let max = 60.0_f32.to_radians();
        self.angle.x = self.angle.x.clamp(-max, max);
        self.angle.z = self.angle.z.clamp(-max, max);
    }

    /// The swing as rotation degrees for a bone.
    pub fn rotation_degrees(&self) -> Vec3 {
        Vec3::new(self.angle.x.to_degrees(), 0.0, self.angle.z.to_degrees())
    }
}

impl Default for PendulumPhysics {
    fn default() -> Self {
        Self::lantern()
    }
}
