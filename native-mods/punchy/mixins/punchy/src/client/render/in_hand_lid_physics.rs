//! Port of `punchy.client.render.InHandLidPhysics`: the lid of a
//! held container-like item (the gift's lid bone, a chest's lid)
//! — it rides on a hinge spring: hand motion and impacts knock
//! it open a few degrees and it rattles back shut. Driven by the
//! definition's `bone_physics` inclination percentages.

/// One lid's hinge state (degrees open).
#[derive(Clone, Copy, Debug, Default)]
pub struct InHandLidPhysics {
    pub angle: f32,
    pub velocity: f32,
}

impl InHandLidPhysics {
    pub fn new() -> Self {
        Self::default()
    }

    /// An impact (landing, a swing stop) knocks the lid.
    pub fn impact(&mut self, strength: f32, impact_inclination_percent: f32) {
        self.velocity += 90.0 * strength.clamp(0.0, 1.0) * (impact_inclination_percent / 100.0);
    }

    pub fn step(&mut self, dt_seconds: f32, hand_acceleration_y: f32) {
        let dt = dt_seconds.clamp(0.0, 0.05);
        // Hinge spring: stiffness 140, damping 9 — a quick rattle.
        let drive = (hand_acceleration_y * 2.0).clamp(-30.0, 30.0);
        let accel = drive - 140.0 * self.angle - 9.0 * self.velocity;
        self.velocity += accel * dt;
        self.angle = (self.angle + self.velocity * dt).clamp(0.0, 45.0);
        if self.angle == 0.0 && self.velocity < 0.0 {
            // The lid lands shut: kill the bounce's downward half.
            self.velocity = 0.0;
        }
    }
}
