//! Port of `punchy.client.state.TridentStateMachine`: a throw wind-up
//! (trident-style use, per `ThrowUse`) loops the handed `use_trident`;
//! releasing after a real charge plays the throw clip for the item's
//! loyalty/riptide state (`ChargedThrow`). Riptide releases keep the
//! spin going while the player riptides.

use super::charged_throw;
use super::throw_use;
use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The trident machine: the wind-up in progress.
#[derive(Clone, Debug, Default)]
pub struct TridentStateMachine {
    winding: bool,
    active_hand: Option<Hand>,
    was_throw_use: bool,
    last_use_ticks: i32,
}

impl TridentStateMachine {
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
        let is_throw = throw_use::is_throw_use(snap);
        if is_throw {
            let hand = snap.used_hand;
            if let Some(name) = first_existing(ctx, &["use_trident"], Some(hand), snap.main_arm) {
                let arm = hand.arm(snap.main_arm);
                if !ctx.owns_current(&name, Some(arm)) {
                    let speed = super::speed_for(ctx, &name);
                    let mut intent = play_intent(Source::SustainedUse, name, hand, speed);
                    if let Intent {
                        action: super::IntentAction::Play(request),
                        ..
                    } = &mut intent
                    {
                        *request = request.clone().looping(true);
                    }
                    out.push(intent);
                }
                self.winding = true;
                self.active_hand = Some(hand);
            }
            self.last_use_ticks = snap.use_ticks;
        } else if self.was_throw_use {
            // Released: a charged wind-up throws.
            if let Some(hand) = self.active_hand {
                if charged_throw::is_charged(self.last_use_ticks) {
                    let item = snap.item_in_hand(hand);
                    let base = charged_throw::throw_clip_base(item);
                    if let Some(name) = first_existing(ctx, &[base], Some(hand), snap.main_arm) {
                        let speed = super::speed_for(ctx, &name);
                        out.push(play_intent(Source::Attack, name, hand, speed));
                    }
                } else if self.winding && ctx.playing {
                    out.push(Intent::stop(Source::SustainedUse, true));
                }
            }
            self.winding = false;
            self.active_hand = None;
        }
        self.was_throw_use = is_throw;
    }

    pub fn is_winding(&self) -> bool {
        self.winding
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
