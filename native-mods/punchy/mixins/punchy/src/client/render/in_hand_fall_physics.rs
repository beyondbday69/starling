//! Port of `punchy.client.render.InHandFallPhysics`: how held
//! items react to the player falling and landing — items dip
//! with the fall speed and bounce once on landing, a spring over
//! the vertical offset driven by the player's vertical velocity
//! (the same input the definition `bone_physics` percentages
//! scale for Bedrock items).

/// The fall/landing spring of one held item.
#[derive(Clone, Copy, Debug, Default)]
pub struct InHandFallPhysics {
    /// Vertical offset in Bedrock units.
    pub offset: f32,
    pub velocity: f32,
    /// Fall speed at the last landing, for the bounce strength.
    pub last_fall_speed: f32,
}

impl InHandFallPhysics {
    pub fn new() -> Self {
        Self::default()
    }

    /// One frame: while falling, the item lags up (offset grows
    /// with fall speed); on landing the spring is kicked by the
    /// recorded fall speed. `fall_translation_percent` is the
    /// definition's scale (100 = full).
    pub fn step(
        &mut self,
        dt_seconds: f32,
        vertical_speed: f32,
        on_ground: bool,
        was_on_ground: bool,
        fall_translation_percent: f32,
    ) {
        let dt = dt_seconds.clamp(0.0, 0.05);
        let scale = fall_translation_percent / 100.0;
        if !on_ground && vertical_speed < 0.0 {
            self.last_fall_speed = vertical_speed;
            let target = (-vertical_speed * 1.5).min(4.0) * scale;
            self.velocity += (target - self.offset) * 40.0 * dt;
        } else {
            if on_ground && !was_on_ground {
                self.velocity -= (-self.last_fall_speed * 3.0).min(12.0) * scale;
                self.last_fall_speed = 0.0;
            }
            // Spring back to rest: stiffness 90, damping 11.
            self.velocity += (-90.0 * self.offset - 11.0 * self.velocity) * dt;
        }
        self.velocity *= 1.0 - (3.0 * dt).min(0.9);
        self.offset = (self.offset + self.velocity * dt).clamp(-6.0, 6.0);
    }
}
