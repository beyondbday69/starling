//! Port of `punchy.client.state.MovementStateMachine`: the movement
//! bookkeeping the pose computation reads — locomotion phase, speed
//! tier, posture transitions. In Java most of this machine's output
//! is procedural pose math applied at render time (Stage 3); the
//! engine-core port keeps the *state* it derives from the same
//! inputs, which the keyframe locomotion machine and the Stage 3
//! pose pass consume.

use super::{EngineCtx, Intent, PlayerSnapshot};
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The locomotion speed tier Java's movement logic branches on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpeedTier {
    #[default]
    Still,
    Walk,
    Run,
    Sprint,
}

/// The movement machine's derived state.
#[derive(Clone, Debug, Default)]
pub struct MovementStateMachine {
    tier: SpeedTier,
    /// Walk-cycle phase in cycles (advances with distance travelled).
    phase: f32,
    /// Smoothed forward speed (blocks/tick), Java's lerped speed.
    smoothed_speed: f32,
    crouching: bool,
    was_on_ground: bool,
    /// Ticks since leaving the ground (the falling machine reads it).
    air_ticks: i32,
}

impl MovementStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        _ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        _out: &mut Vec<Intent>,
    ) {
        let planar = (snap.forward_speed * snap.forward_speed
            + snap.strafe_speed * snap.strafe_speed)
            .sqrt();
        self.smoothed_speed += (planar - self.smoothed_speed) * 0.4;
        self.tier = if !snap.moving || planar < 0.01 {
            SpeedTier::Still
        } else if snap.sprinting {
            SpeedTier::Sprint
        } else if planar > 0.22 {
            SpeedTier::Run
        } else {
            SpeedTier::Walk
        };
        if snap.on_ground && snap.moving {
            // One walk cycle per ~2.2 blocks at walk speed; the phase
            // rate scales with speed as in Java's limb swing.
            self.phase += planar * 0.45;
            if self.phase >= 1.0 {
                self.phase %= 1.0;
            }
        }
        self.crouching = snap.sneaking;
        if snap.on_ground {
            self.air_ticks = 0;
        } else {
            self.air_ticks = self.air_ticks.saturating_add(1);
        }
        self.was_on_ground = snap.on_ground;
    }

    pub fn tier(&self) -> SpeedTier {
        self.tier
    }

    pub fn phase(&self) -> f32 {
        self.phase
    }

    pub fn smoothed_speed(&self) -> f32 {
        self.smoothed_speed
    }

    pub fn is_crouching(&self) -> bool {
        self.crouching
    }

    pub fn air_ticks(&self) -> i32 {
        self.air_ticks
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
