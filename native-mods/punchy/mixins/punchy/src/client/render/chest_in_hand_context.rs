//! Port of `punchy.client.render.ChestInHandContext`: the
//! context a held chest renders with — its variant (plain,
//! trapped, ender), the hand, and the lid hinge the lid physics
//! drives when the hand knocks it.

use super::boat_lid_state::BoatLidState;
use super::in_hand_lid_physics::InHandLidPhysics;
use crate::client::state::Hand;

/// Which chest is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChestKind {
    Chest,
    Trapped,
    Ender,
}

/// A held chest's render context.
#[derive(Clone, Debug)]
pub struct ChestInHandContext {
    pub hand: Hand,
    pub kind: ChestKind,
    pub lid: InHandLidPhysics,
}

impl ChestInHandContext {
    pub fn of(hand: Hand, item_id: &str) -> Self {
        let kind = if item_id.contains("ender_chest") {
            ChestKind::Ender
        } else if item_id.contains("trapped_chest") {
            ChestKind::Trapped
        } else {
            ChestKind::Chest
        };
        Self {
            hand,
            kind,
            lid: InHandLidPhysics::new(),
        }
    }
}

impl BoatLidState for ChestInHandContext {
    fn lid(&self) -> &InHandLidPhysics {
        &self.lid
    }

    fn lid_mut(&mut self) -> &mut InHandLidPhysics {
        &mut self.lid
    }
}
