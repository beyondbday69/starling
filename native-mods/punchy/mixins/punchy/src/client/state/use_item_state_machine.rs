//! Port of `punchy.client.state.UseItemStateMachine`: the generic
//! use path. Specialised uses (shield, bow, crossbow, trident, spear,
//! eat/drink) belong to their own machines; this one covers the rest
//! — items whose use has no dedicated machine get the `useItem` type
//! clip (falling back through the interaction aliases), looped while
//! the use lasts, plus the one-shot interact play for a plain use-key
//! press with an interactable item. Requests go out at SUSTAINED_USE.

use super::use_action_tracker::UseActionTracker;
use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// True when another machine owns this use (so the generic path stays
/// out of the way).
fn specialised(snap: &PlayerSnapshot) -> bool {
    let item = snap.use_item();
    item.is_shield()
        || item.is_bow()
        || item.is_crossbow()
        || item.trident_animation()
        || item.is_spear()
        || item.is_food()
        || item.is_drink()
}

/// The generic use machine: tracker plus the clip it owns.
#[derive(Clone, Debug, Default)]
pub struct UseItemStateMachine {
    pub tracker: UseActionTracker,
    active_clip: Option<String>,
    active_hand: Option<Hand>,
}

impl UseItemStateMachine {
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
        self.tracker.feed(snap);
        let generic_use = snap.using_item && !specialised(snap);
        if generic_use {
            let hand = snap.used_hand;
            let candidates = [
                "use_item",
                "useitem",
                "interaction",
                "interact",
                "mining_use_foward",
                "mining_use_forward",
                "mining_use_digging",
            ];
            if let Some(name) = first_existing(ctx, &candidates, Some(hand), snap.main_arm) {
                let arm = hand.arm(snap.main_arm);
                if !ctx.owns_current(&name, Some(arm)) {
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
                }
                self.active_clip = Some(name);
                self.active_hand = Some(hand);
            }
        } else if self.active_clip.is_some() {
            if let Some(name) = self.active_clip.take() {
                self.active_hand = None;
                if ctx.current_clip == Some(name.as_str()) {
                    out.push(Intent::stop(Source::SustainedUse, true));
                }
            }
        }
        // A fresh generic use also consumes the tracker edge so it
        // doesn't replay next tick.
        if generic_use {
            self.tracker.consume();
        }
    }

    pub fn active_clip(&self) -> Option<&str> {
        self.active_clip.as_deref()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
