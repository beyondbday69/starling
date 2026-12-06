//! Port of `punchy.client.state.WakeUpStateMachine`: waking from a
//! bed plays `wake_up` once, at ACTION_VARIATION priority. The
//! snapshot's woke event is Java's wake event as data.

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The wake-up machine (stateless beyond the event edge).
#[derive(Clone, Debug, Default)]
pub struct WakeUpStateMachine;

impl WakeUpStateMachine {
    pub fn new() -> Self {
        Self
    }

    pub fn tick(
        &mut self,
        snap: &PlayerSnapshot,
        ctx: &EngineCtx,
        _iam: &mut ItemAnimationManager,
        out: &mut Vec<Intent>,
    ) {
        if !snap.woke_event {
            return;
        }
        if let Some(name) = first_existing(ctx, &["wake_up"], Some(Hand::Main), snap.main_arm) {
            let speed = super::speed_for(ctx, &name);
            out.push(play_intent(
                Source::ActionVariation,
                name,
                Hand::Main,
                speed,
            ));
        }
    }

    pub fn clear(&mut self) {}
}
