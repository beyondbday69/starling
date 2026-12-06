//! Port of `punchy.client.state.SpearStateMachine`: a real spear's
//! kinetic charge walks the three couch poses as the use is held —
//! pose 1 on raise, pose 2 as it settles, pose 3 (the handed full
//! couch) at full charge — through the `spearCharge` type's clips.
//! Stage thresholds are in ticks of use, as in Java.

use super::throw_use;
use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// Use ticks at which pose 2 and pose 3 take over.
pub const STAGE_2_TICKS: i32 = 10;
pub const STAGE_3_TICKS: i32 = 20;

/// The spear machine: the stage currently shown.
#[derive(Clone, Debug, Default)]
pub struct SpearStateMachine {
    stage: u8,
    active_hand: Option<Hand>,
}

impl SpearStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    fn stage_for(use_ticks: i32) -> u8 {
        if use_ticks >= STAGE_3_TICKS {
            3
        } else if use_ticks >= STAGE_2_TICKS {
            2
        } else {
            1
        }
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        if throw_use::is_spear_charge(snap) {
            let hand = snap.used_hand;
            let stage = Self::stage_for(snap.use_ticks);
            let base = match stage {
                3 => "use_spear_pose_3",
                2 => "use_spear_pose_2",
                _ => "use_spear_pose_1",
            };
            if stage != self.stage || self.active_hand != Some(hand) {
                if let Some(name) = first_existing(ctx, &[base], Some(hand), snap.main_arm) {
                    let speed = super::speed_for(ctx, &name);
                    let mut intent = play_intent(Source::TwoHandedUse, name, hand, speed);
                    if let Intent {
                        action: super::IntentAction::Play(request),
                        ..
                    } = &mut intent
                    {
                        *request = request.clone().looping(true).hold_on_last_frame(true);
                    }
                    out.push(intent);
                    self.stage = stage;
                    self.active_hand = Some(hand);
                }
            }
        } else if self.stage != 0 {
            if ctx.playing {
                out.push(Intent::stop(Source::TwoHandedUse, true));
            }
            self.stage = 0;
            self.active_hand = None;
        }
    }

    pub fn stage(&self) -> u8 {
        self.stage
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
