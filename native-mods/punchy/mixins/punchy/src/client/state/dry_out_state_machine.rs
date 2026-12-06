//! Port of `punchy.client.state.DryOutStateMachine`: after leaving
//! water still wet, the player wrings/shakes off — the handed
//! `dry_out` clip — once the wetness is draining and nothing more
//! important owns the hands.

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// Wetness above which the player counts as soaked.
pub const SOAKED: f32 = 0.6;

/// The dry-out machine: the was-wet latch.
#[derive(Clone, Debug, Default)]
pub struct DryOutStateMachine {
    was_wet: bool,
    played_for_wetness: bool,
}

impl DryOutStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        let wet = snap.in_water || snap.wetness > SOAKED;
        if wet {
            self.was_wet = true;
            self.played_for_wetness = false;
            return;
        }
        if self.was_wet && !self.played_for_wetness && snap.on_ground && !snap.using_item {
            // Just left the water soaked: dry out with the main hand's
            // arm clip (Java plays the per-arm dry_out clips).
            if let Some(name) = first_existing(ctx, &["dry_out"], Some(Hand::Main), snap.main_arm) {
                let speed = super::speed_for(ctx, &name);
                out.push(play_intent(
                    Source::ActionVariation,
                    name,
                    Hand::Main,
                    speed,
                ));
                self.played_for_wetness = true;
            }
            self.was_wet = false;
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
