//! Port of `punchy.client.state.InspectStateMachine`: on an inspect
//! press, force the `inspect` type for the main hand, resolve its
//! clip (custom entry first, then the type fallback), ask
//! `InspectSound` to cue its sound, set the source hand, and play at
//! SUSTAINED_USE priority. Suppressed while an equip animation owns
//! the handler (Java's equip-in-progress check).

use super::custom_animation_resolver;
use super::inspect_action_tracker::InspectActionTracker;
use super::{EngineCtx, Hand, Intent, PlayerSnapshot, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The inspect machine: just its tracker (the play is one-shot).
#[derive(Clone, Debug, Default)]
pub struct InspectStateMachine {
    pub tracker: InspectActionTracker,
}

impl InspectStateMachine {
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
        self.tracker.feed(snap);
        if !self.tracker.consume() {
            return;
        }
        // Java skips inspect while an equip (hand in/out) is playing.
        if let Some(current) = ctx.current_clip {
            if current.starts_with("hand_in") || current.starts_with("hand_out") {
                return;
            }
        }
        let hand = Hand::Main;
        iam.force_type_once(hand, "inspect");
        let Some(name) = custom_animation_resolver::resolve_custom_clip(
            ctx,
            iam,
            "inspect",
            hand,
            snap.main_arm,
            &snap.main_hand.id,
        ) else {
            return;
        };
        let speed = super::speed_for(ctx, &name);
        let mut intent = play_intent(Source::SustainedUse, name, hand, speed);
        if let Intent {
            action: super::IntentAction::Play(request),
            ..
        } = &mut intent
        {
            // Java sets the source hand and cues the inspect sound
            // before the play; both ride the request to apply time.
            *request = request.clone().source_hand(hand).cue_inspect_sound();
        }
        out.push(intent);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
