//! Port of `punchy.client.state.FireStateMachine`: a player on fire
//! who attacks/uses (the pat-out input) plays `put_out_fire`. The
//! clip interrupts at ATTACK priority, as in Java.

use super::{EngineCtx, Hand, Intent, PlayerSnapshot, first_existing, play_intent};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

/// The fire machine: a latch so one burn doesn't retrigger every tick.
#[derive(Clone, Debug, Default)]
pub struct FireStateMachine {
    latched: bool,
}

impl FireStateMachine {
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
        if !snap.on_fire {
            self.latched = false;
            return;
        }
        let patting = snap.attack_event || snap.swing_event.is_some() || snap.use_held;
        if patting && !self.latched {
            if let Some(name) =
                first_existing(ctx, &["put_out_fire"], Some(Hand::Main), snap.main_arm)
            {
                let speed = super::speed_for(ctx, &name);
                out.push(play_intent(Source::Attack, name, Hand::Main, speed));
                self.latched = true;
            }
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}
