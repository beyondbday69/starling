//! Port of `punchy.client.render.BoatInHandContext`: the
//! context a held boat renders with — the boat type (which
//! wood/model), the hand, and the lid/paddle physics state the
//! frame advances.

use super::in_hand_lid_physics::InHandLidPhysics;
use crate::client::animation::data::math::Vec3;
use crate::client::state::Hand;

/// A held boat's render context.
#[derive(Clone, Debug)]
pub struct BoatInHandContext {
    pub hand: Hand,
    /// Boat item id (`minecraft:oak_boat`, chest boats included).
    pub item_id: String,
    pub has_chest: bool,
    pub lid: InHandLidPhysics,
    /// Paddle rowing phase while held, radians.
    pub paddle_phase: f32,
}

impl BoatInHandContext {
    pub fn new(hand: Hand, item_id: &str) -> Self {
        Self {
            hand,
            item_id: item_id.to_string(),
            has_chest: item_id.contains("chest_boat"),
            lid: InHandLidPhysics::new(),
            paddle_phase: 0.0,
        }
    }

    pub fn step(&mut self, dt_seconds: f32, hand_acceleration: Vec3, rowing: bool) {
        self.lid.step(dt_seconds, hand_acceleration.y);
        if rowing {
            self.paddle_phase += dt_seconds * 4.0;
        }
    }

    /// Paddle swing for this frame, degrees.
    pub fn paddle_degrees(&self) -> f32 {
        (self.paddle_phase).sin() * super::paddle_proxy_tuning::PaddleProxyTuning::SWING_DEGREES
    }
}
