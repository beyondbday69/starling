//! Port of `punchy.client.state.BoatPaddleStateMachine`: tracks each
//! paddle's rowing phase from the boat's paddle states (the snapshot
//! carries them as the two paddle flags — Java reads the boat
//! entity's paddle animations). The rowing machine consumes the
//! phases; Stage 3's pose pass reads them for the arm swings.

use super::{EngineCtx, Intent, PlayerSnapshot, RideKind};
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// One paddle's phase state.
#[derive(Clone, Copy, Debug, Default)]
pub struct Paddle {
    /// Rowing phase 0..1 while this paddle is in the water stroke.
    pub phase: f32,
    pub rowing: bool,
}

/// Both paddles' phases.
#[derive(Clone, Debug, Default)]
pub struct BoatPaddleStateMachine {
    pub left: Paddle,
    pub right: Paddle,
}

impl BoatPaddleStateMachine {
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
        if snap.riding != RideKind::Boat {
            self.left = Paddle::default();
            self.right = Paddle::default();
            return;
        }
        advance(&mut self.left, snap.boat_paddle_left);
        advance(&mut self.right, snap.boat_paddle_right);
    }

    /// True while either paddle is mid-stroke.
    pub fn any_rowing(&self) -> bool {
        self.left.rowing || self.right.rowing
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

fn advance(paddle: &mut Paddle, down: bool) {
    if down {
        paddle.rowing = true;
        paddle.phase += 0.08;
        if paddle.phase >= 1.0 {
            paddle.phase %= 1.0;
        }
    } else {
        paddle.rowing = false;
        paddle.phase = 0.0;
    }
}
