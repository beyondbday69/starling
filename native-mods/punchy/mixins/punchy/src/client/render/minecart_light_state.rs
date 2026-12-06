//! Port of `punchy.client.render.MinecartLightState`: the light
//! a held minecart variant gives off — the furnace cart glows
//! with its fire, the command-block cart pulses; the state is
//! the light level (0–15) the hand pass adds at the item.

use super::minecart_in_hand_context::MinecartKind;

/// The light level a held minecart emits this frame.
pub fn minecart_light(kind: MinecartKind, age_seconds: f32) -> u8 {
    match kind {
        MinecartKind::Furnace => 13,
        MinecartKind::CommandBlock => {
            // A slow pulse between dim and bright.
            let pulse = (age_seconds * 1.5).sin() * 0.5 + 0.5;
            (6.0 + pulse * 6.0) as u8
        }
        _ => 0,
    }
}
