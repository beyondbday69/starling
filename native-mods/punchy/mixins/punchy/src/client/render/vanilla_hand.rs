//! Port of `punchy.client.render.VanillaHand`: which physical
//! hand a vanilla first-person render call is for. Java's type is
//! the two-value side marker the render mixins pass around; the
//! port keeps it as the render layer's own side type, distinct
//! from the engine's `Hand` (a hand is Main/Off; a *rendered* side
//! is Left/Right after the main-arm setting is applied).

use crate::client::state::{Arm, Hand};

/// A rendered side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VanillaHand {
    Left,
    Right,
}

impl VanillaHand {
    /// The rendered side of a hand given the player's main arm.
    pub fn of(hand: Hand, main_arm: Arm) -> Self {
        let arm = match hand {
            Hand::Main => main_arm,
            Hand::Off => main_arm.opposite(),
        };
        match arm {
            Arm::Left => VanillaHand::Left,
            Arm::Right => VanillaHand::Right,
        }
    }

    /// Sign of this side in view space: the right arm's pose
    /// offsets are +x, the left arm's −x (the host's
    /// `player_arm_pose` convention).
    pub fn sign(self) -> f32 {
        match self {
            VanillaHand::Right => 1.0,
            VanillaHand::Left => -1.0,
        }
    }

    pub fn arm(self) -> Arm {
        match self {
            VanillaHand::Left => Arm::Left,
            VanillaHand::Right => Arm::Right,
        }
    }
}
