//! Port of `punchy.client.state.TriggerableStateMachine`: a
//! triggerable key press plays the clip its definition names (a
//! one-shot at ACTION_VARIATION priority, so real actions override
//! it). The name resolves through the resolver chain like any type.

use super::custom_animation_resolver;
use super::triggerable_action_tracker::TriggerableActionTracker;
use super::triggerable_key_resolver;
use super::{EngineCtx, Hand, Intent, PlayerSnapshot, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The triggerable machine: its tracker plus the clip it last fired.
#[derive(Clone, Debug, Default)]
pub struct TriggerableStateMachine {
    pub tracker: TriggerableActionTracker,
    last_fired: Option<String>,
}

impl TriggerableStateMachine {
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
        let Some(event_name) = self.tracker.consume() else {
            return;
        };
        if !triggerable_key_resolver::is_resolvable(&event_name) {
            return;
        }
        let type_key = triggerable_key_resolver::resolve_type_key(&event_name);
        let hand = Hand::Main;
        let Some(name) = custom_animation_resolver::resolve_custom_clip(
            ctx,
            iam,
            &type_key,
            hand,
            snap.main_arm,
            &snap.main_hand.id,
        ) else {
            return;
        };
        let speed = super::speed_for(ctx, &name);
        out.push(play_intent(
            Source::ActionVariation,
            name.clone(),
            hand,
            speed,
        ));
        self.last_fired = Some(name);
    }

    pub fn last_fired(&self) -> Option<&str> {
        self.last_fired.as_deref()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
