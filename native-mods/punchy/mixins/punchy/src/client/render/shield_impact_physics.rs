//! Port of `punchy.client.render.ShieldImpactPhysics`: a blocked
//! hit kicks the shield back and it springs forward again — an
//! impulse on a damped spring over the shield's push-back
//! distance, triggered from the block event the snapshot layer
//! reports as an impact.

/// The shield's push-back spring (0 = at rest pose, 1 = fully
/// pushed back).
#[derive(Clone, Copy, Debug, Default)]
pub struct ShieldImpactPhysics {
    pub displacement: f32,
    pub velocity: f32,
}

impl ShieldImpactPhysics {
    pub fn new() -> Self {
        Self::default()
    }

    /// A blocked hit: full impulse (scaled by the hit's strength,
    /// 0..=1 as the snapshot reports it).
    pub fn impact(&mut self, strength: f32) {
        self.velocity += 14.0 * strength.clamp(0.0, 1.0);
    }

    pub fn step(&mut self, dt_seconds: f32) {
        let dt = dt_seconds.clamp(0.0, 0.05);
        // Stiffness 160, damping 14: back in ~0.35 s with a small
        // overshoot, as Java's spring settles.
        let accel = -160.0 * self.displacement - 14.0 * self.velocity;
        self.velocity += accel * dt;
        self.displacement = (self.displacement + self.velocity * dt).clamp(-0.25, 1.0);
    }

    /// Push-back in blocks along the view direction.
    pub fn offset_blocks(&self) -> f32 {
        self.displacement * 0.12
    }
}
