//! Port of `punchy.client.state.BowStateMachine`: drawing a bow
//! loops the handed `use_bow` (held on its last frame at full draw in
//! Java's tuning); releasing plays the bow-shot clip once. Requests
//! go out at SUSTAINED_USE while drawing, ATTACK for the shot.

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The bow machine: whether the draw clip is up, and the hand using it.
#[derive(Clone, Debug, Default)]
pub struct BowStateMachine {
    drawing: bool,
    active_hand: Option<Hand>,
    was_using_bow: bool,
}

impl BowStateMachine {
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
        let using_bow = snap.using_item && snap.use_item().is_bow();
        if using_bow {
            let hand = snap.used_hand;
            if let Some(name) = first_existing(ctx, &["use_bow"], Some(hand), snap.main_arm) {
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
                self.drawing = true;
                self.active_hand = Some(hand);
            }
        } else if self.was_using_bow {
            // The use just ended: that is the release. Play the shot.
            if let Some(hand) = self.active_hand {
                if let Some(name) = first_existing(
                    ctx,
                    &["use_bow_shot", "bow_shot", "use_bow_shoot"],
                    Some(hand),
                    snap.main_arm,
                ) {
                    let speed = super::speed_for(ctx, &name);
                    out.push(play_intent(Source::Attack, name, hand, speed));
                } else if self.drawing && ctx.playing {
                    out.push(Intent::stop(Source::SustainedUse, true));
                }
            }
            self.drawing = false;
            self.active_hand = None;
        }
        self.was_using_bow = using_bow;
    }

    pub fn is_drawing(&self) -> bool {
        self.drawing
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
