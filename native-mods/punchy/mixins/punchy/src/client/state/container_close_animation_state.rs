//! Port of `punchy.client.state.ContainerCloseAnimationState`: plays
//! the hand's return animation when a container GUI closes (the hands
//! come back from the menu). Java triggers on the screen-close event
//! and plays the hand-in family for the main hand; the interface delay
//! keeps other machines quiet around it.

use super::{Intent, PlayerSnapshot};
use crate::client::animation::animation_intent_coordinator::Source;
use crate::client::animation::item_animation_manager::ItemAnimationManager;

use super::{EngineCtx, Hand, first_existing, play_intent};

/// The container-close animation trigger.
#[derive(Clone, Debug, Default)]
pub struct ContainerCloseAnimationState {
    pending: bool,
}

impl ContainerCloseAnimationState {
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
        if snap.container_closed_event {
            self.pending = true;
        }
        if !self.pending {
            return;
        }
        self.pending = false;
        if snap.main_hand.is_empty() {
            return;
        }
        if let Some(name) =
            first_existing(ctx, &["hand_in", "handin"], Some(Hand::Main), snap.main_arm)
        {
            let speed = super::speed_for(ctx, &name);
            out.push(play_intent(Source::Equip, name, Hand::Main, speed));
        }
    }

    pub fn clear(&mut self) {
        self.pending = false;
    }
}
