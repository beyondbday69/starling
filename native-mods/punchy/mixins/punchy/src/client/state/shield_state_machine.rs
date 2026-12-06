//! Port of `punchy.client.state.ShieldStateMachine`: while a shield
//! is being used — or the use key is still held with a shield in that
//! hand (Java's kept visual hold) — loop the handed `use_shield` at
//! SUSTAINED_USE priority; when the use ends, stop with the blend-out
//! if this machine owns the playing clip.

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The shield machine: the hand/clip it currently owns.
#[derive(Clone, Debug, Default)]
pub struct ShieldStateMachine {
    active_clip: Option<String>,
    active_hand: Option<Hand>,
}

impl ShieldStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    /// The hand whose shield is (visually) in use, if any: the used
    /// hand while using a shield, else either hand whose shield is
    /// kept up by the held use key.
    fn shield_hand(snap: &PlayerSnapshot) -> Option<Hand> {
        if snap.using_item && snap.use_item().is_shield() {
            return Some(snap.used_hand);
        }
        if snap.use_held {
            if snap.main_hand.is_shield() {
                return Some(Hand::Main);
            }
            if snap.off_hand.is_shield() {
                return Some(Hand::Off);
            }
        }
        None
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        match Self::shield_hand(snap) {
            Some(hand) => {
                let Some(name) = first_existing(ctx, &["use_shield"], Some(hand), snap.main_arm)
                else {
                    return;
                };
                let arm = hand.arm(snap.main_arm);
                if ctx.owns_current(&name, Some(arm)) {
                    self.active_clip = Some(name);
                    self.active_hand = Some(hand);
                    return;
                }
                let speed = super::speed_for(ctx, &name);
                let mut intent = play_intent(Source::SustainedUse, name.clone(), hand, speed);
                if let Intent {
                    action: super::IntentAction::Play(request),
                    ..
                } = &mut intent
                {
                    *request = request.clone().looping(true);
                }
                out.push(intent);
                self.active_clip = Some(name);
                self.active_hand = Some(hand);
            }
            None => {
                if let Some(name) = self.active_clip.take() {
                    self.active_hand = None;
                    if ctx.current_clip == Some(name.as_str()) {
                        out.push(Intent::stop(Source::SustainedUse, true));
                    }
                }
            }
        }
    }

    pub fn active_hand(&self) -> Option<Hand> {
        self.active_hand
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
