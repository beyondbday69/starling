//! Port of `punchy.client.state.BoatRowingStateMachine`: riding a
//! boat, loop the `rowing` clip while paddling forward and
//! `rowing_back` while backing up; sit idle in the boat otherwise.

use super::boat_paddle_state_machine::BoatPaddleStateMachine;
use super::{EngineCtx, Hand, Intent, PlayerSnapshot, RideKind, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The boat rowing machine: paddles plus the clip it owns.
#[derive(Clone, Debug, Default)]
pub struct BoatRowingStateMachine {
    pub paddles: BoatPaddleStateMachine,
    active_clip: Option<String>,
}

impl BoatRowingStateMachine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        self.paddles.tick(snap, ctx, iam, out);
        if snap.riding != RideKind::Boat {
            self.active_clip = None;
            return;
        }
        let rowing = self.paddles.any_rowing();
        if rowing {
            let candidates: &[&str] = if snap.forward_speed < -0.01 {
                &["rowing_back", "rowing"]
            } else {
                &["rowing", "rowing_back"]
            };
            if let Some(name) = first_existing(ctx, candidates, Some(Hand::Main), snap.main_arm) {
                if ctx.current_clip != Some(name.as_str()) {
                    let speed = super::speed_for(ctx, &name);
                    let mut intent =
                        play_intent(Source::SustainedUse, name.clone(), Hand::Main, speed);
                    if let Intent {
                        action: super::IntentAction::Play(request),
                        ..
                    } = &mut intent
                    {
                        *request = request.clone().looping(true);
                    }
                    out.push(intent);
                }
                self.active_clip = Some(name);
                return;
            }
        }
        if let Some(name) = self.active_clip.take() {
            if ctx.current_clip == Some(name.as_str()) {
                out.push(Intent::stop(Source::SustainedUse, true));
            }
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
