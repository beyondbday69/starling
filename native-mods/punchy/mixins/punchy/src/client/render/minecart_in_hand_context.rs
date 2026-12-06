//! Port of `punchy.client.render.MinecartInHandContext`: the
//! context a held minecart renders with — its variant (plain,
//! chest, furnace, TNT, hopper, spawner, command block) and the
//! light state of the furnace/command variants.

use crate::client::state::Hand;

/// Which minecart is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinecartKind {
    Plain,
    Chest,
    Furnace,
    Tnt,
    Hopper,
    Spawner,
    CommandBlock,
}

/// A held minecart's render context.
#[derive(Clone, Debug)]
pub struct MinecartInHandContext {
    pub hand: Hand,
    pub kind: MinecartKind,
    /// Wheel spin phase while the hand moves, radians.
    pub wheel_phase: f32,
}

impl MinecartInHandContext {
    pub fn of(hand: Hand, item_id: &str) -> Self {
        let kind = if item_id.contains("chest_minecart") {
            MinecartKind::Chest
        } else if item_id.contains("furnace_minecart") {
            MinecartKind::Furnace
        } else if item_id.contains("tnt_minecart") {
            MinecartKind::Tnt
        } else if item_id.contains("hopper_minecart") {
            MinecartKind::Hopper
        } else if item_id.contains("spawner_minecart") {
            MinecartKind::Spawner
        } else if item_id.contains("command_block_minecart") {
            MinecartKind::CommandBlock
        } else {
            MinecartKind::Plain
        };
        Self {
            hand,
            kind,
            wheel_phase: 0.0,
        }
    }

    pub fn step(&mut self, dt_seconds: f32, hand_speed: f32) {
        self.wheel_phase += dt_seconds * hand_speed * 2.0;
    }
}
