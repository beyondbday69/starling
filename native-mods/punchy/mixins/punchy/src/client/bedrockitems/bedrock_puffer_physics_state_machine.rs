//! Port of `punchy.client.bedrockitems.BedrockPufferPhysicsStateMachine`:
//! the pufferfish bucket's puff state — the fish inflates when the
//! hand jerks (acceleration spike) or the item is used, and deflates
//! slowly back; the puff amount scales the creature bone. A level
//! with a fast attack and a slow release, as the Java machine runs
//! it.

/// Puff state for one pufferfish bucket in hand.
#[derive(Clone, Copy, Debug, Default)]
pub struct BedrockPufferPhysicsStateMachine {
    /// 0 = deflated, 1 = fully puffed.
    pub puff: f32,
}

impl BedrockPufferPhysicsStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    /// A sharp hand motion or a use puffs the fish up.
    pub fn startle(&mut self) {
        self.puff = 1.0;
    }

    /// One frame: relax toward deflated with a ~1.2 s time constant.
    pub fn step(&mut self, dt_seconds: f32) {
        let dt = dt_seconds.clamp(0.0, 0.05);
        self.puff = (self.puff - dt / 1.2).max(0.0);
    }

    /// The creature bone's scale factor (puffed fish is ~1.6×).
    pub fn scale(&self) -> f32 {
        1.0 + self.puff * 0.6
    }
}
